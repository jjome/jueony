use std::{fmt::Write as _, fs::File, io::Read, path::{Path, PathBuf}};

use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::{HWND, POINT, WindowState};
use jueony_editor_native::{user_style_shortcuts::{AssignmentChange, ShortcutError, UserStyleShortcuts}, workspaces::WorkspaceStore};
use jueony_editor_native::view_preferences::{DocumentContentFingerprint, ViewPreferencesStore, style_shortcuts::StyleShortcutSnapshot};

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    static STYLE_TEST_ANCHOR: std::cell::Cell<Option<POINT>> = const { std::cell::Cell::new(None) };
}

/// The style each Ctrl+digit applies, indexed by the digit, as in Hangul.
const DEFAULT_STYLE_KEYS: [&str; 10] = ["개요 8", "바탕글", "본문", "개요 1", "개요 2", "개요 3", "개요 4", "개요 5", "개요 6", "개요 7"];

/// What 스타일's 단축키 column shows for a style name.
pub(super) fn default_style_key_label(name: &str) -> String {
    // Ctrl+Alt+1 on applies 스타일 목록's 11th style on: 개요 9 and 개요 10 come first there.
    match name {
        "개요 9" => return "Ctrl+Alt+1".to_owned(),
        "개요 10" => return "Ctrl+Alt+2".to_owned(),
        _ => {}
    }
    DEFAULT_STYLE_KEYS.iter().position(|key| *key == name).map_or_else(|| "-".to_owned(), |digit| format!("Ctrl+{digit}"))
}

pub(super) fn default_style_shortcut(message: u32, key: super::WPARAM) -> Option<&'static str> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_MENU, VK_SHIFT};
    const NAMES: [&str; 10] = DEFAULT_STYLE_KEYS;
    if message != super::WM_KEYDOWN || !super::pressed(VK_CONTROL.0)
        || super::pressed(VK_MENU.0) || super::pressed(VK_SHIFT.0)
    {
        return None;
    }
    NAMES.get(key.0.checked_sub(usize::from(b'0'))?).copied()
}

impl super::WindowState {
    pub(super) fn handle_default_body_style(&self, hwnd: HWND, key: super::WPARAM, flags: super::LPARAM) -> bool {
        let Some(name) = default_style_shortcut(super::WM_KEYDOWN, key) else { return false };
        if flags.0 & super::PREVIOUS_KEY_STATE == 0 && unsafe { super::GetFocus() } == hwnd {
            self.run_body_format_shortcut(hwnd, |preview| {
                let digit = (key.0 - usize::from(b'0')) as u8;
                let mut keys = self.user_style_shortcuts.borrow_mut();
                let claimed = keys.as_ref().filter(|keys| preview.user_style_claims(keys, digit));
                if let Some(mut store) = self.user_style_workspace() {
                    match self.saved_user_style_scope(preview, &mut store, false) {
                        Ok(Some(scope)) if scope.content.is_none() => {
                            if claimed.is_none() && scope.snapshot.as_ref().is_some_and(|saved| saved.claims(digit)) {
                                return preview.show_notice(user_style_error(ShortcutError::ScopeChanged));
                            }
                        }
                        Ok(Some(scope)) => {
                            let content = scope.content.as_ref().expect("clean style scope");
                            if scope.snapshot.as_ref().is_some_and(|saved| {
                                saved.claims(digit) && saved.slots(content).is_none()
                            }) {
                                return preview.show_notice(user_style_error(ShortcutError::ScopeChanged));
                            }
                            if let Some(claimed) = claimed {
                                if scope.snapshot.as_ref().and_then(|saved| saved.slots(content))
                                    != Some(&claimed.saved_slots())
                                {
                                    return preview.show_notice(user_style_error(ShortcutError::ScopeChanged));
                                }
                            } else {
                                match scope.restore(preview, &mut store) {
                                    Ok(Some(restored)) if preview.user_style_claims(&restored, digit) => {
                                        *keys = Some(restored);
                                    }
                                    Ok(_) => {}
                                    Err(message) => return preview.show_notice(message),
                                }
                            }
                        }
                        Ok(None) if claimed.is_some() && preview.file_path().is_some() && preview.dirty_version().is_none() => {
                            return preview.show_notice(user_style_error(ShortcutError::ScopeChanged));
                        }
                        Ok(None) => {}
                        Err(message) => return preview.show_notice(message),
                    }
                }
                if let Some(keys) = keys.as_mut().filter(|keys| preview.user_style_claims(keys, digit)) {
                    let result = self.user_style_workspace().ok_or(ShortcutError::WorkspaceUnavailable)
                        .and_then(|mut store| preview.apply_user_style_shortcut(keys, &mut store, digit));
                    if let Err(error) = result {
                        preview.show_notice(user_style_error(error));
                    }
                    return;
                }
                if preview.apply_default_body_style(name).is_err() {
                    preview.show_notice("현재 본문에 지정된 기본 스타일을 적용할 수 없습니다.");
                }
            });
        }
        true
    }
}

#[path = "window_gallery_style_shortcuts.rs"]
mod gallery_style_shortcuts;
#[path = "window_character_style_definition.rs"]
mod character_style_definition;
// N013 Agent: the number keys a reassignment proposal reads, its review copy and its apply.
#[path = "window_style_shortcut_agent.rs"]
mod style_shortcut_agent;

const USER_STYLE_DIGIT_TITLE: &str = "사용자 스타일 번호 배정";
const GALLERY_TITLE: &str = "기관 스타일 프로필 미리보기";
const STYLE_PROFILE_ERROR: &str = "프로필의 사용자 스타일 번호 배정을 읽거나 저장할 수 없습니다.";
const GALLERY_IMPORT_ONLY_NOTICE: &str = "기관 스타일 정의만 가져왔습니다. 본문 서식은 바꾸지 않았습니다.";
const GALLERY_BEFORE_FIRST_SAVE: &str =
    "아직 저장하지 않은 새 문서입니다. HWP와 HWPX 두 저장 형식의 검증을 모두 통과한 정의만 가져오며, 본문은 유지합니다.";
const GALLERY_APPLY_STALE_NOTICE: &str =
    "문서 원본 또는 선택이 변경되어 가져온 스타일을 적용하지 않았습니다. 가져온 정의는 문서에 남아 있습니다.";

struct SavedStyleScope {
    store: ViewPreferencesStore,
    workspace: jueony_editor_native::workspaces::WorkspaceId,
    path: std::path::PathBuf,
    content: Option<DocumentContentFingerprint>,
    snapshot: Option<StyleShortcutSnapshot>,
}

impl SavedStyleScope {
    fn restore(&self, preview: &crate::preview::Preview, workspace: &mut WorkspaceStore)
        -> Result<Option<UserStyleShortcuts>, &'static str>
    {
        let restored = self.content.as_ref().and_then(|content| self.snapshot.as_ref()?.slots(content))
            .map(|slots| preview.restore_user_style_shortcuts(workspace, slots).map_err(user_style_error))
            .transpose()?;
        if workspace.state().active_workspace() != Some(self.workspace) {
            return Err(user_style_error(ShortcutError::ScopeChanged));
        }
        Ok(restored)
    }
}

fn user_style_error(error: ShortcutError) -> &'static str {
    match error {
        ShortcutError::AlreadyAssigned => "이 스타일은 이미 다른 번호에 배정되어 있습니다.",
        ShortcutError::ScopeChanged | ShortcutError::SlotChanged | ShortcutError::WorkspaceUnavailable =>
            "이전 번호 배정이 만료되었습니다. 문서와 업무를 확인하고 다시 배정하세요.",
        _ => "현재 본문 또는 선택한 스타일에 번호 배정을 적용할 수 없습니다.",
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(in crate::window) fn set_test_style_menu_position(point: POINT) {
    STYLE_TEST_ANCHOR.set(Some(point));
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(in crate::window) fn replace_test_style_menu_position(point: Option<POINT>) -> Option<POINT> {
    STYLE_TEST_ANCHOR.replace(point)
}

pub(super) fn style_menu_position() -> Result<POINT, &'static str> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(position) = STYLE_TEST_ANCHOR.get() {
        return Ok(position);
    }
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.map_err(|_| "스타일 메뉴 위치를 확인할 수 없습니다.")?;
    Ok(point)
}

impl WindowState {
    fn saved_user_style_scope(
        &self, preview: &crate::preview::Preview, workspace: &mut WorkspaceStore, for_save: bool,
    ) -> Result<Option<SavedStyleScope>, &'static str> {
        let Some(file) = preview.file_path() else { return Ok(None) };
        let dirty = preview.dirty_version().is_some();
        if dirty && for_save {
            return Ok(None);
        }
        workspace.refresh().map_err(|_| STYLE_PROFILE_ERROR)?;
        let Some(id) = workspace.state().active_workspace() else { return Ok(None) };
        let profile = self.view_profile.borrow();
        let profile = profile.as_ref().ok_or(STYLE_PROFILE_ERROR)?;
        let directory = if for_save {
            profile.ensure().map_err(|_| STYLE_PROFILE_ERROR)?
        } else {
            let Some(directory) = profile.existing().map_err(|_| STYLE_PROFILE_ERROR)? else { return Ok(None) };
            directory
        };
        let path = file.canonicalize().map_err(|_| STYLE_PROFILE_ERROR)?;
        let store = crate::preference_session::document(&directory, id, &path).map_err(|_| STYLE_PROFILE_ERROR)?;
        let snapshot = store.load_style_shortcuts().map_err(|_| STYLE_PROFILE_ERROR)?;
        if snapshot.is_none() && !for_save {
            return Ok(None);
        }
        let content = if dirty {
            // A dirty document cannot restore saved styles, but still reserves their digits.
            None
        } else {
            let (bound_path, content) = preview.view_source().map_err(|_| STYLE_PROFILE_ERROR)?;
            if bound_path != path {
                return Err(STYLE_PROFILE_ERROR);
            }
            Some(content)
        };
        Ok(Some(SavedStyleScope { store, workspace: id, path, content, snapshot }))
    }

    /// N013: after a save leaves the document clean, the number keys bound in this
    /// session (for example the declarations of an imported gallery profile, which
    /// always follow an edit) are stored with the saved content, as an assignment
    /// made on a clean saved document is, so a restart restores them. Only keys of
    /// this document whose numbers still name the same stored styles are stored; a
    /// session without numbers leaves the saved record as it is.
    pub(super) fn persist_session_user_style_shortcuts(&self, hwnd: HWND) {
        let slots = {
            let keys = self.user_style_shortcuts.borrow();
            let Some(keys) = keys.as_ref() else { return };
            let preview = self.preview.borrow();
            if !(0..10).any(|digit| preview.user_style_claims(keys, digit)) {
                return;
            }
            keys.saved_slots()
        };
        let Some(mut store) = self.user_style_workspace() else { return };
        let restored = {
            let preview = self.preview.borrow();
            let Ok(Some(saved)) = self.saved_user_style_scope(&preview, &mut store, true) else { return };
            let Some(content) = saved.content else { return };
            if saved.snapshot.as_ref().and_then(|snapshot| snapshot.slots(&content)) == Some(&slots) {
                return;
            }
            let Ok(restored) = preview.restore_user_style_shortcuts(&mut store, &slots) else { return };
            if saved.store.save_style_shortcuts(saved.snapshot.as_ref(), content, slots).is_err() {
                None
            } else {
                Some(restored)
            }
        };
        match restored {
            // The restored keys belong to the saved revision, so the numbers keep working.
            Some(keys) => { self.user_style_shortcuts.replace(Some(keys)); }
            None => self.set_notice(hwnd, "번호 배정을 저장본에 기록하지 못했습니다. 다시 배정하세요."),
        }
    }

    fn user_style_workspace(&self) -> Option<WorkspaceStore> {
        let profile = self.view_profile.borrow();
        crate::workspace_session::WorkspaceSession::existing_store(profile.as_ref()?)
    }

    pub(super) fn preview_style_gallery(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() { return; }
        let Some(mut store) = self.user_style_workspace() else {
            return self.set_notice(hwnd, "미리볼 활성 업무를 확인하세요.");
        };
        let Some(workspace) = store.state().active_workspace().and_then(|id| store.state().workspace(id)) else {
            return self.set_notice(hwnd, "미리볼 활성 업무를 확인하세요.");
        };
        let id = workspace.id();
        let name = workspace.name().to_owned();
        let revision = store.state().revision();
        let profile_directory = store.directory().to_owned();
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let result = (|| {
            let Some(path) = crate::file_dialog::open_style_gallery(hwnd)
                .map_err(|_| "기관 스타일 JSON 선택 창을 열 수 없습니다.")? else { return Ok(()) };
            let scope_changed = "파일 선택 중 문서 또는 활성 업무가 변경되었습니다.";
            let scope_matches = || self.formatting_target_matches(&self.preview.borrow(), &target)
                && self.user_style_workspace().is_some_and(|active|
                    active.directory() == profile_directory && active.state().revision() == revision
                    && active.state().active_workspace() == Some(id));
            if !scope_matches() { return Err(scope_changed); }
            let preview = store.preview_style_gallery(id.get(), &path)
                .map_err(|_| "기관 스타일 JSON의 형식, 파일 무결성 또는 업무 범위를 확인할 수 없습니다.")?;
            if preview.workspace_revision != revision || !scope_matches() {
                return Err(scope_changed);
            }
            let text = {
                let document = self.preview.borrow();
                let current = document.gallery_paragraph_style().ok();
                let catalog = document.stored_body_styles().ok().map(|(_, styles)| styles);
                let next_is_self = current.as_ref().and_then(|style| document.gallery_next_is_self(style));
                style_gallery_text(&name, &preview, current.as_ref(), catalog.as_deref(), next_is_self,
                    |style, fonts| document.gallery_fonts_match(style, fonts))
            };
            let export = |owner| {
                let changed = || "내보내기 중 문서 또는 활성 업무가 변경되었습니다.".to_owned();
                if !scope_matches() { return Err(changed()); }
                let Some(destination) = crate::file_dialog::save_style_gallery(owner)
                    .map_err(|_| "프로필 저장 창을 열 수 없습니다.".to_owned())? else {
                    return Ok("내보내기를 취소했습니다.".to_owned());
                };
                if !scope_matches() { return Err(changed()); }
                let mut active = self.user_style_workspace().ok_or_else(changed)?;
                if active.directory() != profile_directory { return Err(changed()); }
                active.export_reviewed_style_gallery(&preview, &path, &destination)
                    .map_err(|_| "원본, 번호 참조 또는 새 저장 경로를 확인하세요.".to_owned())?;
                Ok("검토한 프로필을 새 파일에 저장했습니다.".to_owned())
            };
            crate::story_dialog::inspect_text_with_child(hwnd, GALLERY_TITLE,
                "읽기 전용 · 번호는 프로필의 선언입니다.", &text, "프로필 원본 내보내기", &export)
                .map_err(|_| "기관 스타일 프로필 미리보기 창을 열 수 없습니다.")
        })();
        self.file_prompt.set(false);
        if let Err(message) = result { self.set_notice(hwnd, message); }
    }

    pub(super) fn import_gallery_paragraph(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) { return; }
        // N013: a never-saved document may import; a saved one must be unchanged since its save.
        let (eligible, before_first_save) = {
            let preview = self.preview.borrow();
            let before_first_save = preview.gallery_import_before_first_save();
            ((before_first_save || !preview.has_unsaved_changes()) && preview.gallery_paragraph_style().is_ok(),
                before_first_save)
        };
        if !eligible {
            return self.set_notice(hwnd, "변경 사항을 저장한 뒤 일반 본문 문단에서 기관 스타일을 가져오세요.");
        }
        let Some(mut store) = self.user_style_workspace() else {
            return self.set_notice(hwnd, "기관 스타일을 가져올 활성 업무를 확인하세요.");
        };
        let Some(workspace) = store.state().active_workspace() else {
            return self.set_notice(hwnd, "기관 스타일을 가져올 활성 업무를 확인하세요.");
        };
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let approval = (|| {
            let Some(path) = crate::file_dialog::open_style_gallery(hwnd)
                .map_err(|_| "기관 스타일 JSON 선택 창을 열 수 없습니다.")? else { return Ok(None) };
            let current = || !self.tsf_is_composing() && self.formatting_target_matches(&self.preview.borrow(), &target);
            if !current() { return Err("파일 선택 중 문서 또는 활성 업무가 변경되었습니다."); }
            let review = store.preview_style_gallery(workspace.get(), &path)
                .map_err(|_| "기관 스타일 JSON 또는 업무 범위를 확인할 수 없습니다.")?;
            let choices: Vec<_> = review.entries.iter().enumerate()
                .filter(|(_, entry)| entry.supports_style_import())
                .map(|(index, entry)| (index as u16, entry.label.clone())).collect();
            let index = match choices.as_slice() {
                [] => return Err("가져올 수 있는 스타일 항목이 기관 프로필에 없습니다."),
                [(index, _)] => *index,
                _ => {
                    let point = style_menu_position()?;
                    let Some(index) = crate::preview::body_font_menu::choose_declaration(
                        hwnd, point.x, point.y, &choices, None,
                    ).map_err(|_| "기관 스타일 항목 목록을 열 수 없습니다.")? else { return Ok(None) };
                    index
                }
            };
            let entry = review.entries.get(usize::from(index)).ok_or("선택한 기관 스타일 항목을 찾을 수 없습니다.")?;
            let entry_id = entry.id.clone();
            let mut comparison = format!("기관: {} · 프로필: {} · 항목: {}", review.organization, review.profile_name, entry.label);
            for style in &entry.styles {
                let title = if style.style_type == 1 {
                    format!("새 글자 스타일: {}", style.name)
                } else {
                    let next = &entry.styles[style.next_package_index];
                    format!("새 문단 스타일: {} · 다음 스타일: {}", style.name, next.name)
                };
                comparison.push_str(&format!("\n{title}\n정의 SHA-256: {}", style.definition_sha256));
            }
            // N013: the profile's number declarations are bound after the import under
            // this same approval, all or none.
            if !review.declared_shortcuts.is_empty() {
                comparison.push_str("\n\n번호 선언 · 가져온 뒤 모든 선언이 문서의 스타일과 정의에 맞을 때만 한 번에 배정");
                for binding in &review.declared_shortcuts {
                    comparison.push_str(&format!("\nCtrl+{}: {}", binding.slot, binding.style_name));
                }
            }
            if !current() { return Err("파일 선택 중 문서 또는 활성 업무가 변경되었습니다."); }
            let before = if before_first_save {
                GALLERY_BEFORE_FIRST_SAVE
            } else {
                "본문과 저장된 스타일·번호 지정은 유지합니다."
            };
            if !crate::model_dialog::confirm_gallery_style_import(hwnd, before, &comparison)
                .map_err(|_| "기관 스타일 확인 창을 열 수 없습니다.")? {
                return Ok(None);
            }
            let review = review.select_import_entry(&entry_id).map_err(|_| "선택한 기관 스타일 항목이 변경되었습니다.")?;
            Ok(Some((path, review)))
        })();
        self.file_prompt.set(false);
        match approval {
            Ok(Some((path, review))) => {
                let mut imported = None;
                self.run_formatting_edit(hwnd, target, |preview| {
                    let notice = match preview.import_gallery_styles(&mut store, &review, &path) {
                        Ok(ids) => {
                            imported = Some(ids);
                            "검토한 기관 스타일 정의를 추가했습니다."
                        }
                        Err(jueony_editor_native::DocumentError::StaleVersion) =>
                            "기관 프로필 또는 활성 업무가 변경되었습니다. 다시 선택하세요.",
                        Err(error) => style_import_error_notice(error),
                    };
                    preview.show_notice(notice);
                });
                if let Some(ids) = imported {
                    self.offer_imported_gallery_style(hwnd, &ids);
                    self.bind_declared_after_gallery_import(hwnd, &mut store, &review, &path);
                }
            },
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    fn offer_imported_gallery_style(&self, hwnd: HWND, ids: &[u8]) {
        use crate::preview::body_style_selection::BodyStyleSelection;
        use jueony_editor_native::CharacterStyleSelection;

        enum Target {
            Paragraph(BodyStyleSelection),
            Character(CharacterStyleSelection),
        }
        let rows_for = |catalog: &[(u8, String)], action| -> Vec<_> {
            ids.iter().filter_map(|id| {
                catalog.iter().find(|(candidate, _)| candidate == id)
                    .map(|(id, name)| (u16::from(*id), format!("{action}: {name}")))
            }).collect()
        };
        let (selection, mut rows) = {
            let preview = self.preview.borrow();
            let Ok(paragraph) = preview.capture_body_style_application() else { return };
            let rows = rows_for(&paragraph.declarations, "선택 문단에 적용");
            if rows.is_empty() {
                let Ok((selection @ CharacterStyleSelection::Body { .. }, declarations)) =
                    preview.capture_character_style_selection() else { return };
                let rows = rows_for(&declarations, "선택 글자에 적용");
                if rows.is_empty() { return; }
                (Target::Character(selection), rows)
            } else {
                (Target::Paragraph(paragraph), rows)
            }
        };
        const KEEP: u16 = 256;
        rows.push((KEEP, "가져오기만 완료".into()));
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        let Ok(point) = style_menu_position() else { return };
        self.file_prompt.set(true);
        let choice = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &rows, None);
        self.file_prompt.set(false);
        // Closing the list and choosing "import only" both leave the body as it was.
        let Some(id) = choice.ok().flatten().and_then(|id| u8::try_from(id).ok()) else {
            return self.set_notice(hwnd, GALLERY_IMPORT_ONLY_NOTICE);
        };
        if self.tsf_is_composing() { return; }
        // A document source or selection replaced while the list was open is refused by the
        // formatting target check; the imported definitions stay in the document either way.
        self.run_formatting_edit(hwnd, target, |preview| {
            let applied = match selection {
                Target::Paragraph(selection) => preview.apply_imported_body_style_selection(selection, id),
                Target::Character(selection) => preview.apply_character_style_selection(selection, id),
            };
            match applied {
                Ok(()) => preview.show_notice("가져온 기관 스타일을 적용했습니다."),
                Err(jueony_editor_native::DocumentError::StaleVersion) => preview.show_notice(GALLERY_APPLY_STALE_NOTICE),
                Err(_) => preview.show_notice("현재 선택에 기관 스타일을 적용할 수 없습니다."),
            }
        });
    }

    pub(super) fn configure_user_style_shortcut(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let Some(mut store) = self.user_style_workspace() else {
            return self.set_notice(hwnd, "번호를 배정할 활성 업무를 확인하세요.");
        };
        self.file_prompt.set(true);
        let configured = self.choose_user_style_shortcut(hwnd, &scope, &mut store);
        self.file_prompt.set(false);
        match configured {
            Ok(Some(keys)) => {
                self.user_style_shortcuts.replace(Some(keys));
                self.set_notice(hwnd, "현재 문서와 업무의 번호 배정을 적용했습니다.");
            }
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    fn choose_user_style_shortcut(
        &self, hwnd: HWND, scope: &super::window_paragraph_tabs::FormattingTarget, store: &mut WorkspaceStore,
    ) -> Result<Option<UserStyleShortcuts>, &'static str> {
        use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW};
        use windows::core::{PCWSTR, w};

        let Some(digit) = crate::story_dialog::edit_single_line(
            hwnd, USER_STYLE_DIGIT_TITLE, "현재 문서와 업무에서 사용할 번호 (0~9)", "1",
        ).map_err(|_| "번호 입력 창을 열 수 없습니다.")? else { return Ok(None) };
        let [digit] = digit.trim().as_bytes() else { return Err("0~9의 숫자 하나를 입력하세요.") };
        if !digit.is_ascii_digit() {
            return Err("0~9의 숫자 하나를 입력하세요.");
        }
        let digit = digit - b'0';
        let stale = "문서 또는 활성 업무가 변경되었습니다.";
        let (mut keys, old, choices, replaces_scope, document, saved_scope) = {
            let preview = self.preview.borrow();
            if !self.formatting_target_matches(&preview, scope) { return Err(stale) }
            let saved_scope = self.saved_user_style_scope(&preview, store, true)?;
            let restored = saved_scope.as_ref().map(|saved| saved.restore(&preview, store)).transpose()?.flatten();
            let current = self.user_style_shortcuts.borrow();
            let (keys, old, choices, replaces_scope) = preview.user_style_configuration(
                if saved_scope.is_some() { restored.as_ref() } else { current.as_ref() }, store, digit,
            ).map_err(user_style_error)?;
            let document = preview.file_path().map_or_else(
                || "제목 없는 현재 문서".into(), |path| path.display().to_string(),
            );
            (keys, old, choices, replaces_scope, document, saved_scope)
        };
        let workspace = store.state().active_workspace().and_then(|id| store.state().workspace(id))
            .ok_or(stale)?;
        let workspace = format!("{} (ID {})", workspace.name(), workspace.id().get());
        const CLEAR: u16 = 256;
        const SWAP_FIRST: u16 = CLEAR + 1;
        const RESET_ALL: u16 = SWAP_FIRST + 10;
        let slots = keys.saved_slots();
        let other_digit = |style: u8| {
            (0..10u8).find(|&number| number != digit
                && slots[usize::from(number)].as_ref().is_some_and(|choice| choice.id == style))
        };
        let mut rows: Vec<_> = choices.iter().map(|choice| {
            let display = other_digit(choice.id).map_or_else(
                || choice.name.clone(), |from| format!("{} (Ctrl+{from})", choice.name),
            );
            (u16::from(choice.id), display)
        }).collect();
        if let Some(old) = old.as_ref() {
            for (other, choice) in slots.iter().enumerate() {
                if let Some(choice) = choice.as_ref().filter(|choice| choice.id != old.id) {
                    rows.push((SWAP_FIRST + other as u16, format!("Ctrl+{digit} ↔ Ctrl+{other} 배정 교환 · {}", choice.name)));
                }
            }
        }
        if slots.iter().flatten().count() >= 2 {
            rows.push((RESET_ALL, "사용자 번호 배정 모두 해제".into()));
        }
        rows.push((CLEAR, "배정 해제".into()));
        let point = style_menu_position()?;
        let Some(chosen) = crate::preview::body_font_menu::choose_declaration(
            hwnd, point.x, point.y, &rows, old.as_ref().map(|choice| u16::from(choice.id)),
        ).map_err(|_| "스타일 목록을 열 수 없습니다.")? else { return Ok(None) };
        let reset_all = chosen == RESET_ALL;
        let swap = (SWAP_FIRST..RESET_ALL).contains(&chosen);
        let replacement = match chosen {
            CLEAR | RESET_ALL => None,
            id if swap => Some(slots.get(usize::from(id - SWAP_FIRST))
                .and_then(Option::as_ref).cloned().ok_or("교환할 번호 배정을 확인하세요.")?),
            id => Some(choices.into_iter().find(|choice| u16::from(choice.id) == id)
                .ok_or("선택한 스타일을 확인하세요.")?),
        };
        let move_from = replacement.as_ref().and_then(|choice| other_digit(choice.id).map(|from| (from, choice.id)));
        let swap_with = if swap {
            let (from, _) = move_from.ok_or("교환할 번호 배정을 확인하세요.")?;
            Some((from, old.as_ref().ok_or("교환할 번호 배정을 확인하세요.")?.clone()))
        } else {
            None
        };
        let label = |choice: Option<&jueony_editor_native::user_style_shortcuts::StyleChoice>| {
            choice.map_or_else(|| "기본 동작".into(), |choice| format!("[{}] {}", choice.id, choice.name))
        };
        let old_name = label(old.as_ref());
        let new_name = label(replacement.as_ref());
        let reset = if replaces_scope { "\n이 창의 이전 세션 배정을 비웁니다." } else { "" };
        let lifetime = if saved_scope.is_some() { "이 문서의 현재 저장본에 배정을 저장할까요?" } else { "이번 세션에 적용할까요?" };
        let release = move_from.map_or_else(String::new, |(from, _)| {
            let after = if swap { old_name.as_str() } else { "기본 동작" };
            format!("\nCtrl+{from}: {new_name} → {after}")
        });
        let changes = if reset_all {
            slots.iter().enumerate().filter_map(|(number, choice)| {
                let style = choice.as_ref()?;
                Some(format!("Ctrl+{number}: {} → 기본 동작", label(Some(style))))
            }).collect::<Vec<_>>().join("\n")
        } else {
            format!("Ctrl+{digit}: {old_name} → {new_name}{release}")
        };
        let question = format!("업무: {workspace}\n문서: {document}\n대상: 현재 문서의 문단 스타일\n{changes}{reset}\n{lifetime}");
        let question: Vec<_> = question.encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("사용자 스타일 번호 확인"), MB_YESNO | MB_DEFBUTTON2) } != IDYES {
            return Ok(None);
        }
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, scope) { return Err(stale) }
        // Refresh the original profile as part of the model update, and ensure
        // the window did not change to a different profile during the dialog.
        let active = self.user_style_workspace().ok_or(stale)?;
        if active.directory() != store.directory() { return Err(stale) }
        // Changes are visible together only after the saved profile is published.
        let mut assignments = Vec::new();
        if reset_all {
            assignments.extend(slots.iter().enumerate().filter_map(|(number, choice)| {
                Some(AssignmentChange { digit: number as u8, expected: Some(choice.as_ref()?.id), replacement: None })
            }));
        } else {
            if let Some((from, style)) = move_from {
                assignments.push(AssignmentChange { digit: from, expected: Some(style), replacement: None });
            }
            assignments.push(AssignmentChange { digit, expected: old.map(|choice| choice.id), replacement });
            if let Some((from, old)) = swap_with {
                assignments.push(AssignmentChange { digit: from, expected: None, replacement: Some(old) });
            }
        }
        for assignment in assignments {
            preview.replace_user_style_shortcut(&mut keys, store, assignment).map_err(user_style_error)?;
        }
        if let Some(saved) = saved_scope {
            let (path, content) = preview.view_source().map_err(|_| STYLE_PROFILE_ERROR)?;
            if path != saved.path || Some(content) != saved.content
                || store.state().active_workspace() != Some(saved.workspace)
            {
                return Err(stale);
            }
            saved.store.save_style_shortcuts(saved.snapshot.as_ref(), content, keys.saved_slots())
                .map_err(|_| STYLE_PROFILE_ERROR)?;
        }
        Ok(Some(keys))
    }

    pub(super) fn change_next_paragraph_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let chosen = (|| -> Result<_, String> {
            let scope = self.next_style_scope()?;
            let Some(review) = self.choose_next_style_review(hwnd)? else { return Ok(None) };
            let comparison = self.preview.borrow().check_next_style_review(&review, scope)
                .map_err(|error| error.to_string())?;
            if !crate::model_dialog::confirm_next_style(hwnd, &comparison.before, &comparison.after)
                .map_err(|_| "다음 문단 스타일 확인 창을 열 수 없습니다.")? {
                return Ok(None);
            }
            if self.tsf_is_composing() || self.next_style_scope()? != scope {
                return Err("확인 중 문서 또는 활성 업무가 변경되었습니다.".into());
            }
            Ok(Some((review, scope)))
        })();
        self.file_prompt.set(false);
        match chosen {
            Ok(Some((review, scope))) => self.run_formatting_edit(hwnd, target, |preview| {
                match preview.apply_next_style_review(review, scope) {
                    Ok(()) => preview.show_notice("다음 문단 스타일을 변경했습니다."),
                    Err(error) => preview.show_notice(&error.to_string()),
                }
            }),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, &message),
        }
    }

    pub(super) fn change_style_definition_alignment(&self, hwnd: HWND) {
        use jueony_editor_native::{DocumentError, ParagraphAlignment::{Center, Left, Right}};
        enum Owner {
            Body,
            Header(crate::preview::HeaderFooterSelection),
            Footnote(u32, jueony_editor_native::note_editing::FootnoteStyleAlignment),
            Nested(jueony_editor_native::NestedCellAddress),
        }

        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let open = || {
            let (version, mut styles) = self.preview.borrow().stored_body_styles()
                .map_err(|_| "문서의 문단 스타일을 확인할 수 없습니다.")?;
            styles.retain(|(id, _)| *id != 0);
            if styles.is_empty() {
                return Err("정렬을 변경할 문단 스타일이 없습니다.");
            }
            let point = style_menu_position()?;
            let choose = crate::preview::body_font_menu::choose_declaration;
            let Some(id) = choose(hwnd, point.x, point.y, &styles, None)
                .map_err(|_| "문단 스타일 메뉴를 열 수 없습니다.")? else { return Ok(None) };
            let name = &styles.iter().find(|(candidate, _)| *candidate == id)
                .ok_or("선택한 문단 스타일을 찾을 수 없습니다.")?.1;
            let (shape, current, owner) = {
                let preview = self.preview.borrow();
                if !self.formatting_target_matches(&preview, &scope) {
                    return Err("서식을 열었을 때의 대상이 변경되었습니다.");
                }
                match preview.plain_body_style_alignment(version, id) {
                    Ok((shape, current)) => (shape, current, Owner::Body),
                    Err(DocumentError::Unsupported) => match preview.header_style_alignment(version, id) {
                        Ok((shape, current, header)) => (shape, current, Owner::Header(header)),
                        Err(DocumentError::Unsupported) => {
                            match preview.footnote_style_alignment(version, id) {
                                Ok((page, footnote)) => (footnote.shape, footnote.alignment, Owner::Footnote(page, footnote)),
                                Err(DocumentError::Unsupported) => {
                                    let (shape, current, address) = preview.nested_style_alignment(version, id)
                                        .map_err(|_| "이 문단 스타일의 정의를 변경할 수 없습니다.")?;
                                    (shape, current, Owner::Nested(address))
                                }
                                Err(_) => return Err("이 문단 스타일의 정의를 변경할 수 없습니다."),
                            }
                        }
                        Err(_) => return Err("이 문단 스타일의 정의를 변경할 수 없습니다."),
                    },
                    Err(_) => return Err("이 문단 스타일의 정의를 변경할 수 없습니다."),
                }
            };
            let alignments = [Left, Center, Right];
            let options = alignments.iter().enumerate()
                .map(|(index, alignment)| (index as u8, style_alignment_label(*alignment).to_owned()))
                .collect::<Vec<_>>();
            let current_item = alignments.iter().position(|alignment| *alignment == current)
                .map(|index| index as u16);
            let Some(choice) = choose(hwnd, point.x, point.y, &options, current_item)
                .map_err(|_| "정렬 메뉴를 열 수 없습니다.")? else { return Ok(None) };
            let alignment = alignments[usize::from(choice)];
            if alignment == current {
                return Ok(None);
            }
            let scope_label = match &owner {
                Owner::Body => String::new(),
                Owner::Header(_) => "1구역 홀수 쪽 머리말 · ".to_owned(),
                Owner::Footnote(page, note) => format!("{}쪽 본문 {}문단 각주 · ", page + 1, note.address.anchor.index + 1),
                Owner::Nested(address) => {
                    let [outer, leaf] = address.path.as_slice() else { return Err("중첩 셀의 위치를 확인할 수 없습니다."); };
                    format!("바깥 셀 {}행 {}열 · 중첩 셀 {}행 {}열 · ", outer.row + 1, outer.column + 1, leaf.row + 1, leaf.column + 1)
                }
            };
            let label = |alignment| format!("{scope_label}{name} (#{id}) · {}", style_alignment_label(alignment));
            let approved = crate::model_dialog::confirm_style_alignment(hwnd, &label(current), &label(alignment))
                .map_err(|_| "정렬 변경 확인 창을 열 수 없습니다.")?;
            Ok(approved.then_some((version, id, shape, alignment, owner)))
        };
        self.file_prompt.set(true);
        let chosen = open();
        self.file_prompt.set(false);
        let (version, id, shape, alignment, owner) = match chosen {
            Ok(Some(edit)) => edit,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        if self.tsf_is_composing() {
            return;
        }
        self.run_formatting_edit(hwnd, scope, |preview| {
            let edited = match owner {
                Owner::Body => preview.set_plain_body_style_alignment(version, id, shape, alignment),
                Owner::Header(header) => preview.set_header_style_alignment(version, header, id, shape, alignment),
                Owner::Footnote(page, footnote) => preview.set_footnote_style_alignment(version, page, footnote, alignment),
                Owner::Nested(address) => preview.set_nested_style_alignment(version, &address, id, shape, alignment),
            };
            match edited {
                Ok(true) => preview.show_notice("문단 스타일 정의의 정렬을 변경했습니다."),
                Ok(false) => {}
                Err(_) => preview.show_notice("문서의 기존 배치를 보존할 수 없어 정렬을 변경하지 않았습니다."),
            }
        });
    }

    pub(super) fn delete_unused_style(&self, hwnd: HWND, character: bool) {
        use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW};
        use windows::core::{PCWSTR, w};

        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        let styles = {
            let preview = self.preview.borrow();
            if character { preview.stored_character_styles() }
            else { preview.stored_body_styles().map(|(_, styles)| styles) }
        };
        let Ok(mut styles) = styles else { return self.set_notice(hwnd, "스타일 목록을 열 수 없습니다."); };
        let kind = if character { "글자" } else { "문단" };
        let title = if character { w!("미사용 글자 스타일 삭제") } else { w!("미사용 문단 스타일 삭제") };
        styles.retain(|(id, _)| *id != 0);
        let Ok(point) = style_menu_position() else { return };
        self.file_prompt.set(true);
        let selected = (|| {
            let id = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &styles, None).ok()??;
            let (_, name) = styles.iter().find(|(candidate, _)| *candidate == id)?;
            let question: Vec<_> = format!("{kind} 스타일 [{id}] {name}을 삭제할까요?\r\n기본 제공 스타일과 참조 중인 스타일은 삭제할 수 없습니다.")
                .encode_utf16().chain([0]).collect();
            (unsafe { MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), title, MB_YESNO | MB_DEFBUTTON2) } == IDYES)
                .then_some(id)
        })();
        self.file_prompt.set(false);
        let Some(id) = selected else { return };
        if self.tsf_is_composing() { return; }
        self.run_formatting_edit(hwnd, target, |preview| {
            let deleted = if character { preview.delete_unused_character_style(id) }
                else { preview.delete_unused_paragraph_style(id) };
            match deleted {
                Ok(()) => preview.show_notice(&format!("미사용 {kind} 스타일을 삭제했습니다.")),
                Err(jueony_editor_native::DocumentError::StaleVersion) => preview.show_notice("대상 문서가 변경되었습니다."),
                Err(_) => preview.show_notice(&format!("삭제할 수 있는 미사용 사용자 {kind} 스타일을 선택하세요.")),
            }
        });
    }

    pub(super) fn rename_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // G038: after an order move the manager reopens on the moved style with the new
        // revision and neighbors, so a style can travel several positions. Every step
        // stays one edit and one Undo, checked against the document as it is then.
        let mut reopened: Option<u8> = None;
        loop {
            let Ok((version, declarations)) = self.preview.borrow().stored_body_styles() else {
                return self.set_notice(hwnd, "문서의 문단 스타일을 확인할 수 없습니다.");
            };
            if declarations.iter().all(|(id, _)| *id == 0) {
                return self.set_notice(hwnd, "이름을 바꿀 문단 스타일이 없습니다.");
            }
            let Some(scope) = self.capture_formatting_target(hwnd) else { return };
            let moved = std::cell::Cell::new(None);
            self.file_prompt.set(true);
            let chosen = choose_style_rename(hwnd, &declarations, reopened.take(), |id| {
                let preview = self.preview.try_borrow().map_err(|_| "문서 또는 선택이 변경되었습니다.")?;
                if !self.formatting_target_matches(&preview, &scope) {
                    return Err("문서 또는 선택이 변경되었습니다.");
                }
                preview.next_body_style_for_rename(version, id).map_err(|_| "다음 스타일을 읽을 수 없습니다.")
            }, |from, to| {
                use jueony_editor_native::DocumentError;
                let stale = "문서 또는 선택이 변경되었습니다.";
                let mut preview = self.preview.try_borrow_mut().map_err(|_| stale)?;
                if self.tsf_is_composing() || !self.formatting_target_matches(&preview, &scope) {
                    return Err(stale);
                }
                preview.move_body_style(version, from, to).map_err(|error| match error {
                    DocumentError::StaleVersion | DocumentError::InvalidRange =>
                        "문서 또는 스타일 순서가 변경되었습니다.",
                    _ => "현재 문서에서 이 스타일을 이동할 수 없습니다.",
                })?;
                preview.show_notice("문단 스타일 순서를 변경했습니다.");
                self.sync_active_tsf(&mut preview);
                super::invalidate(hwnd);
                // Adjacent definitions were exchanged: the moved style now has the neighbor's ID.
                moved.set(Some(to.0));
                Ok(())
            });
            self.file_prompt.set(false);
            match chosen {
                Ok(Some((id, name))) => return self.confirm_current_style_rename(hwnd, scope, id, &name),
                Ok(None) => match moved.take() {
                    Some(id) if !self.tsf_is_composing() && self.drain_tsf(hwnd, false) => reopened = Some(id),
                    _ => return,
                },
                Err(message) => return self.set_notice(hwnd, message),
            }
        }
    }

    fn confirm_current_style_rename(
        &self, hwnd: HWND, scope: super::window_paragraph_tabs::FormattingTarget, id: u8, name: &str,
    ) {
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &scope) {
            drop(preview);
            return self.set_notice(hwnd, "서식을 열었을 때의 대상이 변경되었습니다.");
        }
        let review = self.active_document_tab().map(|tab| preview.review_current_style_rename(tab, id, name))
            .transpose().map(Option::flatten);
        drop(preview);
        let review = match review {
            Ok(Some((review, comparison))) => {
                self.file_prompt.set(true);
                let confirmed = crate::model_dialog::confirm_style_rename(hwnd, &comparison.before, &comparison.after);
                self.file_prompt.set(false);
                match confirmed {
                    Ok(true) => match review.approve(name) {
                        Ok(approved) => Some(approved),
                        Err(error) => return self.set_notice(hwnd, error.to_string()),
                    },
                    Ok(false) => return,
                    Err(error) => return self.set_notice(hwnd, error.to_string()),
                }
            }
            Ok(None) => None,
            Err(_) => return self.set_notice(hwnd, "새 이름의 길이, 공백, 중복 여부를 확인하세요."),
        };
        self.run_formatting_edit(hwnd, scope, |preview| {
            use jueony_editor_native::DocumentError;
            let result = match review {
                Some(approved) => self.active_document_tab()
                    .ok_or(DocumentError::StaleVersion)
                    .and_then(|tab| preview.apply_reviewed_style_rename(tab, approved).map_err(|_| DocumentError::StaleVersion)),
                None => preview.rename_body_style(id, name),
            };
            match result {
                Ok(()) => preview.show_notice("문단 스타일 이름을 변경했습니다."),
                Err(DocumentError::InvalidRange) => preview.show_notice("새 이름의 길이, 공백, 중복 여부를 확인하세요."),
                Err(_) => preview.show_notice("선택한 문단 스타일의 이름을 바꿀 수 없습니다."),
            }
        });
    }

    pub(super) fn create_body_character_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Ok(range) = self.preview.borrow().body_character_style_source() else {
            return self.set_notice(hwnd, "일반 본문 한 문단에서 같은 글자 모양의 범위를 선택하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let name = crate::story_dialog::edit_single_line(
            hwnd, "새 글자 스타일", "선택한 글자 모양을 저장할 이름", "",
        );
        self.file_prompt.set(false);
        match name {
            Ok(Some(name)) => self.run_formatting_edit(hwnd, scope, |preview| {
                use jueony_editor_native::DocumentError;
                let notice = match preview.create_body_character_style(range, &name) {
                    Ok(()) => "새 글자 스타일을 만들었습니다.",
                    Err(DocumentError::InvalidRange) => "스타일 이름과 기존 이름과의 중복 여부를 확인하세요.",
                    Err(DocumentError::StaleVersion) => "문서 또는 선택이 변경되었습니다.",
                    Err(_) => "같은 글자 모양의 일반 본문 범위를 선택하세요.",
                };
                preview.show_notice(notice);
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "글자 스타일 이름 창을 열 수 없습니다."),
        }
    }

    pub(super) fn rename_stored_character_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(target) = self.capture_formatting_target(hwnd) else { return };
        let choices = self.preview.borrow().stored_character_styles().unwrap_or_default();
        if choices.is_empty() {
            return self.set_notice(hwnd, "이름을 바꿀 글자 스타일이 없습니다.");
        }
        self.file_prompt.set(true);
        let selected = (|| {
            let point = style_menu_position()?;
            let Some(id) = crate::preview::body_font_menu::choose_declaration(
                hwnd, point.x, point.y, &choices, None,
            ).map_err(|_| "글자 스타일 목록을 열 수 없습니다.")? else { return Ok(None) };
            if !self.formatting_target_matches(&self.preview.borrow(), &target) {
                return Err("스타일 선택 중 문서가 변경되었습니다.");
            }
            let (_, old) = choices.iter().find(|(style, _)| *style == id)
                .ok_or("선택한 글자 스타일을 찾을 수 없습니다.")?;
            let name = crate::story_dialog::edit_single_line(hwnd, "글자 스타일 이름 변경", "새 이름", old)
                .map_err(|_| "글자 스타일 이름 창을 열 수 없습니다.")?;
            Ok(name.filter(|name| name != old).map(|name| (id, name)))
        })();
        self.file_prompt.set(false);
        match selected {
            Ok(Some((id, name))) => self.run_formatting_edit(hwnd, target, |preview| {
                let notice = match preview.rename_stored_character_style(id, &name) {
                    Ok(()) => "글자 스타일 이름을 변경했습니다.",
                    Err(error) => style_import_error_notice(error),
                };
                preview.show_notice(notice);
            }),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn choose_character_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_character_style_selection();
        let Ok((selection, declarations)) = captured else {
            return self.set_notice(hwnd, "글자 스타일을 적용할 한 문단의 글자 범위와 저장된 스타일을 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let point = match style_menu_position() {
            Ok(point) => point,
            Err(message) => return self.set_notice(hwnd, message),
        };
        self.file_prompt.set(true);
        let chosen = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &declarations, None);
        self.file_prompt.set(false);
        match chosen {
            Ok(Some(style)) => self.run_formatting_edit(hwnd, scope, |preview| {
                if preview.apply_character_style_selection(selection, style).is_err() {
                    preview.show_notice("현재 선택 범위에 글자 스타일을 적용할 수 없습니다.");
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "글자 스타일 메뉴를 열 수 없습니다."),
        }
    }

    pub(super) fn export_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let catalog = self.preview.borrow().stored_body_styles();
        let Ok((version, declarations)) = catalog else {
            return self.set_notice(hwnd, "문서의 문단 스타일을 확인할 수 없습니다.");
        };
        let characters = self.preview.borrow().stored_character_styles().unwrap_or_default();
        let catalog = style_transfer_catalog(declarations, characters);
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let result = choose_style_export(hwnd, &catalog);
        self.file_prompt.set(false);
        let (path, id, name) = match result {
            Ok(Some(choice)) => choice,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, &message),
        };
        let preview = self.preview.borrow();
        if self.tsf_is_composing() || !self.formatting_target_matches(&preview, &scope) {
            drop(preview);
            return self.set_notice(hwnd, "스타일을 선택할 때의 원본 문서가 변경되었습니다.");
        }
        let exported = if id.character {
            preview.export_character_style(version, id.id, &name, path)
        } else {
            preview.export_body_style(version, id.id, &name, path)
        };
        drop(preview);
        let message = match exported {
            Ok(()) if id.character => "글자 스타일 사본을 저장했습니다.",
            Ok(()) => "문단 스타일 사본을 저장했습니다.",
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::Unsupported)) =>
                "빈 HWPX 문서와 모양이 일치하는 스타일만 내보낼 수 있습니다.",
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::InvalidRange)) =>
                "스타일 사본의 이름과 기존 기본 이름과의 중복 여부를 확인하세요.",
            Err(error) => super::file_error_message(error),
        };
        self.set_notice(hwnd, message);
    }

    pub(super) fn export_portable_style_bundle(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) { return; }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let Ok((version, declarations)) = self.preview.borrow().stored_body_styles() else {
            return self.set_notice(hwnd, "문단 스타일 목록을 열 수 없습니다.");
        };
        self.file_prompt.set(true);
        let selected = (|| {
            const FINISH: u16 = 256;
            let mut roots = Vec::new();
            loop {
                if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), &scope) {
                    return Err("선택 중 문서 또는 활성 업무가 변경되었습니다.");
                }
                let mut options: Vec<_> = if roots.len() < 64 {
                    declarations.iter().filter(|(id, _)| !roots.contains(id))
                        .map(|(id, name)| (u16::from(*id), format!("묶음에 추가: {name}"))).collect()
                } else { Vec::new() };
                if !roots.is_empty() {
                    options.push((FINISH, format!("선택 {}개와 연결된 다음 스타일 저장…", roots.len())));
                }
                let point = style_menu_position()?;
                let Some(choice) = crate::preview::body_font_menu::choose_declaration(
                    hwnd, point.x, point.y, &options, None,
                ).map_err(|_| "문단 스타일 목록을 열 수 없습니다.")? else { return Ok(None) };
                if choice == FINISH { break; }
                roots.push(u8::try_from(choice).map_err(|_| "문단 스타일을 확인할 수 없습니다.")?);
            }
            crate::file_dialog::save_portable_styles(hwnd).map(|path| path.map(|path| (path, roots)))
                .map_err(|_| "스타일 묶음을 저장할 새 JSON 파일을 선택하세요.")
        })();
        self.file_prompt.set(false);
        let (path, roots) = match selected {
            Ok(Some(selected)) => selected,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), &scope) {
            return self.set_notice(hwnd, "선택 중 문서 또는 활성 업무가 변경되었습니다.");
        }
        let notice = match self.document_file_session().publish_portable_paragraph_style_roots(&path, version, &roots) {
            Ok(()) => "선택한 문단 스타일과 연결된 다음 스타일을 한 파일에 저장했습니다.",
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::Unsupported)) =>
                "서식을 그대로 내보낼 수 있는 문단 스타일을 선택하세요. 연결된 스타일은 총 64개까지 지원합니다.",
            Err(error) => super::file_error_message(error),
        };
        self.set_notice(hwnd, notice);
    }

    pub(super) fn export_portable_styles(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Ok((version, declarations)) = self.preview.borrow().stored_body_styles() else {
            return self.set_notice(hwnd, "문서의 문단 스타일을 확인할 수 없습니다.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let characters = self.preview.borrow().stored_character_styles().unwrap_or_default();
        let mut catalog = style_transfer_catalog(declarations, characters);
        catalog.sort_unstable_by_key(|(style, _)| style.id);
        self.file_prompt.set(true);
        let result = (|| {
            let Some(id) = select_transfer_style(hwnd, &catalog)? else { return Ok(None); };
            let preview = self.preview.borrow();
            if self.tsf_is_composing() || !self.formatting_target_matches(&preview, &scope) {
                return Err("스타일을 선택할 때의 원본 문서가 변경되었습니다.");
            }
            drop(preview);
            let path = crate::file_dialog::save_portable_styles(hwnd)
                .map_err(|_| "스타일을 저장할 새 JSON 파일을 선택하세요.")?;
            Ok(path.map(|path| (path, id)))
        })();
        self.file_prompt.set(false);
        let (path, style) = match result {
            Ok(Some(choice)) => choice,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), &scope) {
            return self.set_notice(hwnd, "스타일을 선택할 때의 원본 문서가 변경되었습니다.");
        }
        let result = self.document_file_session().publish_portable_styles(&path, version, style);
        let message = match result {
            Ok(()) => "선택한 스타일을 JSON 파일로 저장했습니다.",
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::Unsupported)) =>
                "선택한 스타일의 서식과 다음 스타일 연결을 확인하세요.",
            Err(error) => super::file_error_message(error),
        };
        self.set_notice(hwnd, message);
    }

    pub(super) fn import_portable_styles(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(version) = self.preview.borrow().page_with_version().map(|(version, _)| version) else {
            return self.set_notice(hwnd, "스타일을 가져올 대상 문서를 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let selected = (|| {
            let Some(path) = crate::file_dialog::open_portable_styles(hwnd)
                .map_err(|_| "스타일 파일을 열 수 없습니다.")? else { return Ok(None); };
            let current = || !self.tsf_is_composing() && self.formatting_target_matches(&self.preview.borrow(), &scope);
            if !current() { return Err("파일 선택 중 대상 문서가 변경되었습니다."); }
            let review = jueony_editor_native::workspaces::PortableStyleImportReview::read(&path)
                .map_err(|_| "가져올 수 있는 문단 또는 글자 스타일 JSON을 선택하세요.")?;
            let styles = review.styles();
            let mut definitions = String::new();
            for style in styles {
                if style.style_type == 0 {
                    let next = &styles[style.next_package_index];
                    definitions.push_str(&format!("문단: {} · 다음 스타일: {}\r\n", style.name, next.name));
                } else {
                    definitions.push_str(&format!("글자: {}\r\n", style.name));
                }
            }
            let summary = format!("스타일 정의 {}개를 현재 문서에 추가합니다.", styles.len());
            if !crate::model_dialog::confirm_portable_style_import(hwnd, &summary, &definitions)
                .map_err(|_| "스타일 가져오기 확인 창을 열 수 없습니다.")? {
                return Ok(None);
            }
            if !current() { return Err("확인 중 대상 문서가 변경되었습니다."); }
            Ok(Some((path, review)))
        })();
        self.file_prompt.set(false);
        match selected {
            Ok(Some((path, review))) => self.run_formatting_edit(hwnd, scope, |preview| {
                let message = match preview.import_portable_styles(version, &path, &review) {
                    Ok(()) => "스타일을 가져왔습니다.",
                    Err(jueony_editor_native::DocumentError::StaleVersion) =>
                        "확인한 JSON 원본 또는 대상 문서가 변경되었습니다. 파일을 다시 선택하세요.",
                    Err(jueony_editor_native::DocumentError::Unsupported) =>
                        "스타일의 JSON 형식과 대상 문서에 있는 서식을 확인하세요.",
                    Err(error) => style_import_error_notice(error),
                };
                preview.show_notice(message);
            }),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn import_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let version = self.preview.borrow().page_with_version().map(|(version, _)| version);
        let Some(version) = version else {
            return self.set_notice(hwnd, "스타일을 가져올 대상 문서를 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let result = choose_style_import(hwnd);
        self.file_prompt.set(false);
        match result {
            Ok(Some(choice)) => self.run_formatting_edit(hwnd, scope, |preview| {
                let _source = match choice.hold_source() {
                    Ok(source) => source,
                    Err(message) => return preview.show_notice(message),
                };
                let imported = if choice.id.character {
                    preview.import_character_style(version, &choice.bytes, choice.id.id, &choice.name)
                } else {
                    preview.import_body_style(version, &choice.bytes, choice.id.id, &choice.name)
                };
                match imported {
                    Ok(()) if choice.id.character => preview.show_notice("글자 스타일을 가져왔습니다."),
                    Ok(()) => preview.show_notice("문단 스타일을 가져왔습니다."),
                    Err(error) => preview.show_notice(style_import_error_notice(error)),
                }
            }),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn create_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_style_selection();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "스타일을 가져올 한 문단의 본문 범위를 선택하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let name = crate::story_dialog::edit_single_line(
            hwnd, "새 문단 스타일", "현재 문단에 연결된 스타일을 복제할 이름", "",
        );
        self.file_prompt.set(false);
        match name {
            Ok(Some(name)) => self.run_formatting_edit(hwnd, scope, |preview| {
                match preview.create_body_style_from_selection(captured, &name) {
                    Ok(()) => preview.show_notice("새 문단 스타일을 만들었습니다."),
                    Err(jueony_editor_native::DocumentError::InvalidRange) => {
                        preview.show_notice("스타일 이름과 기존 이름과의 중복 여부를 확인하세요.");
                    }
                    Err(_) => preview.show_notice("현재 선택에서 문단 스타일을 만들 수 없습니다."),
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "문단 스타일 이름 창을 열 수 없습니다."),
        }
    }

    /// A click on the 서식 tab's style gallery applies that style at once, as in Hangul.
    pub(super) fn apply_named_body_style(&self, hwnd: HWND, name: &str) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_style_application();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "스타일을 바꿀 일반 본문 문단에 커서를 놓으세요.");
        };
        let Some(id) = captured.declarations.iter().find(|(_, declared)| declared == name).map(|(id, _)| *id) else {
            return self.set_notice(hwnd, &format!("이 문서에는 '{name}' 스타일이 없습니다."));
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.run_formatting_edit(hwnd, scope, |preview| {
            if preview.apply_body_style_selection(captured, id).is_err() {
                preview.show_notice("현재 선택 문단에 스타일을 적용할 수 없습니다.");
            }
        });
    }

    pub(super) fn choose_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let story = self.preview.borrow().story_format_target().is_some_and(|target| {
            !matches!(target, jueony_editor_native::text_format::FormatTarget::Body { .. })
        });
        if story {
            return self.choose_story_style(hwnd);
        }
        let captured = self.preview.borrow().capture_body_style_application();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "스타일을 바꿀 일반 본문 문단에 커서를 놓으세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        // Hangul's 스타일 dialog shows the shapes of whichever style is chosen in its list.
        let details = {
            let preview = self.preview.borrow();
            captured.declarations.iter().map(|(id, _)| preview.paragraph_style_details(*id)).collect()
        };
        self.file_prompt.set(true);
        let keys = captured.declarations.iter().map(|(_, name)| default_style_key_label(name)).collect();
        let choice = crate::style_dialog::choose_style(hwnd, captured.declarations.clone(), captured.current, details, keys);
        self.file_prompt.set(false);
        match choice {
            Some(crate::style_dialog::StyleChoice::Apply(id)) => self.run_formatting_edit(hwnd, scope, |preview| {
                if preview.apply_body_style_selection(captured, id).is_err() {
                    preview.show_notice("현재 선택 문단에 스타일을 적용할 수 없습니다.");
                }
            }),
            Some(crate::style_dialog::StyleChoice::Command(command)) => unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, windows::Win32::Foundation::WPARAM(command as usize), windows::Win32::Foundation::LPARAM(0),
                );
            },
            None => {}
        }
    }
}

fn style_gallery_text(
    workspace: &str,
    preview: &jueony_editor_native::workspaces::StyleGalleryPreview,
    current: Option<&jueony_editor_native::ParagraphStyleBasics>,
    catalog: Option<&[(u8, String)]>,
    next_is_self: Option<bool>,
    fonts_match: impl Fn(&jueony_editor_native::ParagraphStyleBasics, &[String; 7]) -> bool,
) -> String {
    let mut text = format!(
        "업무: {workspace} ({})\r\n프로필: {} ({})\r\n기관: {}\r\n원본 SHA-256: {}\r\n",
        preview.workspace_id, preview.profile_name, preview.profile_id, preview.organization, preview.source_sha256,
    );
    let flag = |value| if value { "켜짐" } else { "꺼짐" };
    if let Some(current) = current {
        let _ = write!(text, "\r\n현재 문단 스타일 [{}] {}\r\n글자 크기 {}pt · 굵게 {} · 기울임 {} · 정렬 {}\r\n",
            current.id, current.name, f64::from(current.font_size) / 100.0,
            flag(current.bold), flag(current.italic), current.alignment);
    } else {
        text.push_str("\r\n현재 선택에서 비교할 본문 문단 스타일을 확인할 수 없습니다.\r\n");
    }
    let uniquely_named_current = next_is_self.is_some() && current.is_some_and(|current| {
        let mut definitions = preview.entries.iter().flat_map(|entry| &entry.styles)
            .filter(|style| style.matches_name(&current.name));
        let Some(definition) = definitions.next() else { return false; };
        definitions.next().is_none() && catalog.is_some_and(|styles| {
            let mut matches = styles.iter().filter(|(_, name)| definition.matches_name(name));
            matches.next().is_some_and(|(id, _)| *id == current.id) && matches.next().is_none()
        })
    });
    for entry in &preview.entries {
        let _ = write!(text, "\r\n{} ({})\r\n", entry.label, entry.id);
        for style in &entry.styles {
            let _ = write!(text, "[{}] {} ({})\r\n정의 SHA-256: {}\r\n",
                style.package_index, style.name, style.english_name, style.definition_sha256);
            let Some(current) = current else { continue };
            let same_name = style.matches_name(&current.name);
            if style.style_type != 0 {
                if same_name { text.push_str("같은 이름 · 다른 정의 (글자 스타일)\r\n"); }
                continue;
            }
            let basic = &style.basics;
            let differences = [
                (basic.font_size != f64::from(current.font_size)).then(|| format!("글자 크기 {}pt", basic.font_size / 100.0)),
                (basic.bold != current.bold).then(|| format!("굵게 {}", flag(basic.bold))),
                (basic.italic != current.italic).then(|| format!("기울임 {}", flag(basic.italic))),
                (basic.alignment != current.alignment).then(|| format!("정렬 {}", basic.alignment)),
            ].into_iter().flatten().collect::<Vec<_>>();
            if differences.is_empty() {
                if fonts_match(current, &basic.fonts) {
                    text.push_str("일곱 언어 글꼴과 비교한 기본 서식 일치 · 전체 정의는 확인하지 않음\r\n");
                    if same_name && uniquely_named_current
                        && next_is_self.is_some_and(|stored| stored != (style.next_package_index == style.package_index))
                    {
                        text.push_str("다음 스타일 참조 차이 · 한쪽만 자기 자신을 참조합니다.\r\n");
                    }
                } else {
                    text.push_str("비교한 기본 서식 일치 · 글꼴 일치를 확인할 수 없음\r\n");
                }
            } else {
                if same_name { text.push_str("같은 이름 · 다른 정의\r\n"); }
                let _ = write!(text, "프로필의 다른 기본 서식: {}\r\n", differences.join(" · "));
            }
        }
    }
    if !preview.declared_shortcuts.is_empty() {
        text.push_str("\r\n번호 선언\r\n");
        for binding in &preview.declared_shortcuts {
            let _ = write!(text, "Ctrl+{}: {}\r\n", binding.slot, binding.style_name);
            let ids: Vec<_> = catalog.into_iter().flatten()
                .filter(|(_, name)| binding.matches_name(name)).map(|(id, _)| *id).collect();
            let mut definitions = preview.entries.iter().flat_map(|entry| &entry.styles)
                .filter(|style| binding.matches_name(&style.name));
            let definition = definitions.next();
            let message = match (catalog, ids.as_slice(), definition) {
                (None, _, _) => "문서 스타일 목록 확인 불가",
                (_, [], _) => "문서에 이 이름의 문단 스타일 없음",
                (_, [id], definition) => {
                    let _ = write!(text, "문서 스타일 ID [{id}] · ");
                    match (definition, current) {
                        (None, _) => "프로필에서 비교할 정의 없음",
                        (Some(_), _) if definitions.next().is_some() => "프로필에서 참조하는 이름이 모호함",
                        (Some(style), _) if style.style_type != 0 => "프로필 참조가 글자 스타일임",
                        (_, Some(style)) if style.id != *id => "현재 선택 문단과 다른 스타일",
                        (Some(definition), Some(style)) => {
                            let basic = &definition.basics;
                            if basic.font_size != f64::from(style.font_size) || basic.bold != style.bold
                                || basic.italic != style.italic || basic.alignment != style.alignment
                            {
                                "같은 이름의 기본 서식 차이"
                            } else if fonts_match(style, &basic.fonts) {
                                "기본 서식·글꼴 확인 · 전체 정의 미확인"
                            } else {
                                "글꼴 참조 확인 불가"
                            }
                        }
                        _ => "현재 선택 문단에서 비교 불가",
                    }
                }
                _ => "문서 스타일 이름이 모호함",
            };
            let _ = write!(text, "{message}\r\n");
        }
        text.push_str("번호 선언은 기관 스타일 가져오기 검토 또는 '기관 프로필 번호 선언 적용…'에서 확인한 뒤에만 배정합니다.\r\n");
    }
    text
}

fn style_alignment_label(alignment: jueony_editor_native::ParagraphAlignment) -> &'static str {
    use jueony_editor_native::ParagraphAlignment::*;
    match alignment {
        Justify => "양쪽",
        Left => "왼쪽",
        Center => "가운데",
        Right => "오른쪽",
        Distribute => "배분",
        Split => "나눔",
    }
}

const IMPORT_PATH_TITLE: &str = "스타일 원본 문서";
const IMPORT_NAME_TITLE: &str = "가져올 문단 스타일 이름";
const EXPORT_NAME_TITLE: &str = "문단 스타일 사본 이름";
const RENAME_STYLE_TITLE: &str = "문단 스타일 관리";
const MAX_STYLE_SOURCE_BYTES: u64 = 64 * 1024 * 1024;

/// Shows the style manager for the style chosen from the list, or directly for
/// `preselected` when the manager reopens after an order move.
fn choose_style_rename(
    hwnd: HWND, declarations: &[(u8, String)], preselected: Option<u8>,
    next_style: impl Fn(u8) -> Result<Option<u8>, &'static str>,
    move_style: impl Fn(&(u8, String), &(u8, String)) -> Result<(), &'static str>,
) -> Result<Option<(u8, String)>, &'static str> {
    let id = match preselected {
        Some(id) => id,
        None => {
            let point = style_menu_position()?;
            let visible: Vec<_> = declarations.iter().filter(|(id, _)| *id != 0).cloned().collect();
            let chosen = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &visible, None)
                .map_err(|_| "문단 스타일 메뉴를 열 수 없습니다.")?;
            let Some(id) = chosen else { return Ok(None) };
            id
        }
    };
    let row = declarations.iter().position(|(entry, _)| *entry == id)
        .ok_or("선택한 스타일을 찾을 수 없습니다.")?;
    let original = &declarations[row];
    let next = next_style(id)?.map(|next| {
        declarations.iter().find(|(candidate, _)| *candidate == next)
            .map_or_else(|| format!("#{next}"), |(_, label)| format!("{label} (#{next})"))
    }).unwrap_or_else(|| "없음".into());
    let label = format!("{} (#{id}) · 다음 {next}", original.1);
    let neighbors = [row.checked_sub(1), row.checked_add(1)].map(|index| {
        index.and_then(|index| declarations.get(index))
            .filter(|(neighbor, _)| *neighbor != 0 && neighbor.abs_diff(id) == 1)
    });
    let name = crate::story_dialog::edit_style_name(
        hwnd, RENAME_STYLE_TITLE, &label, &original.1, neighbors.map(|neighbor| neighbor.is_some()),
        &|direction| move_style(original, neighbors[direction].ok_or("인접한 문단 스타일이 없습니다.")?),
    ).map_err(|_| "문단 스타일 창을 열 수 없습니다.")?;
    Ok(name.map(|name| (id, name)))
}

#[derive(Clone, Copy)]
struct TransferStyleId { id: u8, character: bool }

fn style_transfer_catalog(paragraphs: Vec<(u8, String)>, characters: Vec<(u8, String)>) -> Vec<(TransferStyleId, String)> {
    paragraphs.into_iter().map(|(id, name)| (TransferStyleId { id, character: false }, name))
        .chain(characters.into_iter().map(|(id, name)| (TransferStyleId { id, character: true }, name)))
        .collect()
}

fn select_transfer_style(hwnd: HWND, catalog: &[(TransferStyleId, String)]) -> Result<Option<u8>, &'static str> {
    let point = style_menu_position()?;
    let options = catalog.iter().map(|(id, name)| {
        (id.id, if id.character { format!("{name} (글자)") } else { name.clone() })
    }).collect::<Vec<_>>();
    crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &options, None)
        .map_err(|_| "스타일 메뉴를 열 수 없습니다.")
}

fn choose_style_export(
    hwnd: HWND, declarations: &[(TransferStyleId, String)],
) -> Result<Option<(std::path::PathBuf, TransferStyleId, String)>, String> {
    if declarations.is_empty() {
        return Err("내보낼 문단 스타일이 없습니다.".into());
    }
    let Some(selected) = select_transfer_style(hwnd, declarations)? else { return Ok(None) };
    let Some(&(id, ref source_name)) = declarations.iter().find(|(id, _)| id.id == selected) else {
        return Err("선택한 스타일을 찾을 수 없습니다.".into());
    };
    let name = crate::story_dialog::edit_single_line(
        hwnd, EXPORT_NAME_TITLE, "새 HWPX 문서에서 사용할 스타일 이름", &format!("{source_name} 사본"),
    ).map_err(|_| "스타일 이름 창을 열 수 없습니다.")?;
    let Some(name) = name else { return Ok(None) };
    let path = crate::file_dialog::save_paragraph_style_copy(hwnd).map_err(|error| error.to_string())?;
    Ok(path.map(|path| (path, id, name)))
}

struct StyleImportChoice {
    bytes: Vec<u8>,
    id: TransferStyleId,
    name: String,
    source: jueony_editor_native::Jueony,
    version: jueony_editor_native::DocumentVersion,
}

fn style_import_error_notice(error: jueony_editor_native::DocumentError) -> &'static str {
    use jueony_editor_native::DocumentError;
    match error {
        DocumentError::InvalidRange => "스타일 이름과 중복 여부를 확인하세요.",
        DocumentError::DocumentNotFound | DocumentError::StaleVersion => "대상 문서가 변경되었습니다.",
        DocumentError::ProtectedDocument => "보호된 대상 문서에는 스타일을 가져올 수 없습니다.",
        DocumentError::Unsupported => "대상 문서에서 원본 스타일에 맞는 리소스 또는 다음 스타일을 확인할 수 없습니다.",
        DocumentError::ContentLoss => "대상 문서의 내용을 보존하며 스타일을 가져올 수 없습니다.",
        _ => "스타일 가져오기를 완료할 수 없습니다.",
    }
}

impl StyleImportChoice {
    fn hold_source(&self) -> Result<File, &'static str> {
        use jueony_editor_native::FileError;
        self.source.hold_verified_source(self.version).map_err(|error| match error {
            FileError::ExternalChange | FileError::NotFound => "선택한 원본 파일이 변경되었습니다. 스타일을 다시 선택하세요.",
            _ => "선택한 원본 파일을 잠글 수 없습니다. 파일 사용을 마친 뒤 다시 시도하세요.",
        })
    }
}

fn choose_style_import(hwnd: HWND) -> Result<Option<StyleImportChoice>, &'static str> {
    let Some(path) = crate::story_dialog::edit_single_line(
        hwnd, IMPORT_PATH_TITLE, "HWP 또는 HWPX 원본 파일의 전체 경로", "",
    ).map_err(|_| "원본 경로 입력 창을 열 수 없습니다.")? else { return Ok(None) };
    let path = PathBuf::from(path);
    let bytes = read_style_source(&path)?;
    let fingerprint = DocumentContentFingerprint::of(&bytes);
    let mut source = jueony_editor_native::open();
    let version = source.open_file(path).map_err(|error| match error {
        jueony_editor_native::FileError::FormatMismatch => "원본 파일의 확장자와 실제 문서 형식이 다릅니다.",
        _ => "원본 한글 문서를 읽을 수 없습니다.",
    })?;
    if source.view_source(version).ok().map(|(_, stamp)| stamp) != Some(fingerprint) {
        return Err("선택한 원본 파일이 변경되었습니다. 스타일을 다시 선택하세요.");
    }
    let declarations = source.paragraph_style_declarations(version)
        .map_err(|_| "원본 문단 스타일을 읽을 수 없습니다.")?;
    let characters = source.character_style_declarations(version).map_err(|_| "원본 글자 스타일을 읽을 수 없습니다.")?;
    let declarations = style_transfer_catalog(declarations, characters);
    if declarations.is_empty() {
        return Err("원본에 가져올 문단 또는 글자 스타일이 없습니다.");
    }
    let style_name = |wanted| declarations.iter().find(|(candidate, _)| !candidate.character && candidate.id == wanted)
        .map(|(_, name)| name.as_str());
    let point = style_menu_position()?;
    let options: Vec<_> = declarations.iter().map(|(id, name)| {
        let label = if id.character {
            format!("{name} (글자)")
        } else {
            let next = source.next_paragraph_style(version, id.id).ok().flatten();
            match next {
                Some(next) if next == id.id => format!("{name} · 다음: 자기 자신"),
                Some(next) => format!("{name} · 다음: {}", style_name(next).unwrap_or("확인 불가")),
                None => format!("{name} · 다음: 확인 불가"),
            }
        };
        (id.id, label)
    }).collect();
    let Some(selected) = crate::preview::body_font_menu::choose_declaration(
        hwnd, point.x, point.y, &options, None,
    ).map_err(|_| "원본 스타일 메뉴를 열 수 없습니다.")? else { return Ok(None); };
    let (id, original_name) = declarations.iter().find(|(id, _)| id.id == selected)
        .ok_or("선택한 원본 스타일을 찾을 수 없습니다.")?;
    let name = crate::story_dialog::edit_single_line(
        hwnd, IMPORT_NAME_TITLE, "대상 문서에서 사용할 고유한 이름", original_name,
    ).map_err(|_| "스타일 이름 입력 창을 열 수 없습니다.")?;
    Ok(name.map(|name| StyleImportChoice { bytes, id: *id, name, source, version }))
}

fn read_style_source(path: &Path) -> Result<Vec<u8>, &'static str> {
    if !path.is_absolute() || crate::file_dialog::document_format(path).is_none() {
        return Err("HWP 또는 HWPX 파일의 전체 경로를 입력하세요.");
    }
    let file = File::open(path).map_err(|_| "원본 파일을 열 수 없습니다.")?;
    let metadata = file.metadata().map_err(|_| "원본 파일 정보를 읽을 수 없습니다.")?;
    if !metadata.is_file() || metadata.len() > MAX_STYLE_SOURCE_BYTES {
        return Err("64 MiB 이하의 원본 파일을 선택하세요.");
    }
    let mut bytes = Vec::new();
    file.take(MAX_STYLE_SOURCE_BYTES + 1).read_to_end(&mut bytes)
        .map_err(|_| "원본 파일을 읽을 수 없습니다.")?;
    if bytes.len() as u64 > MAX_STYLE_SOURCE_BYTES {
        return Err("64 MiB 이하의 원본 파일을 선택하세요.");
    }
    Ok(bytes)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_g039_style_alignment_test.rs"]
mod g039_win32;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    mod unused_character_style {
        include!("window_unused_character_style_test.rs");
    }
    mod gallery_fixture {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/style_gallery_profile.rs"));
    }

    use std::{cell::RefCell, path::{Path, PathBuf}};

    use jueony_editor_native::{BodyUnderline, DocumentFormat, Paragraph, ParagraphAlignment, ReplaceText, TextPosition, TextRange};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP},
            WindowsAndMessaging::{
                FindWindowExW, GetWindowLongPtrW, GWLP_USERDATA, IDOK, KillTimer, PostMessageW,
                SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW, SetTimer, ShowWindow,
                WM_CHAR, WM_CLOSE, WM_COMMAND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
            },
        },
    };
    use windows::core::{PCWSTR, w};
    use super::{EXPORT_NAME_TITLE, IMPORT_NAME_TITLE, IMPORT_PATH_TITLE};

    use crate::window::{
        HWND, MenuCommand, Window, WindowState, dpi, on_test_desktop,
        window_body_font::tests::{
            StylePick, choose_in_style_dialog, choose_last_popup_entry, operate_popup, operate_popup_with, send_command,
        },
        window_tabs_test::{answer_single_line_dialog, shortcut},
    };
    use crate::selection::Direction;

    #[test]
    fn n020_style_modal_routes_keys_to_the_owned_dialog_and_rechecks_context() {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use jueony_editor_native::view_preferences::{ViewPreferences, ViewPreferencesStore};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use std::cell::Cell;
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus, VK_ESCAPE, VK_SPACE},
            WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetWindow,
                GetWindowTextLengthW, IsChild, IsWindow, WINDOW_EX_STYLE, WM_KEYUP, WS_OVERLAPPEDWINDOW},
        };

        #[derive(Clone, Copy)]
        enum Choice { Cancel, Confirm, BlockedNewTab, StaleTab, StaleWorkspace }

        struct ModalCase { peer: HWND, choice: Choice, workspace: PathBuf }
        thread_local! {
            static CASE: RefCell<Option<ModalCase>> = const { RefCell::new(None) };
            static OBSERVED: Cell<Option<bool>> = const { Cell::new(None) };
            static PHASE: Cell<&'static str> = const { Cell::new("before modal") };
        }

        unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return }
            let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
            let Some(case) = CASE.take() else { return };
            let found = (|| {
                PHASE.set("active modal and initial control");
                if unsafe { GetActiveWindow() } != dialog || !unsafe { IsChild(dialog, GetFocus()) }.as_bool()
                    || unsafe { IsWindowEnabled(owner) }.as_bool() { return None; }
                unsafe {
                    PHASE.set("unrelated window focus");
                    let _ = SetActiveWindow(case.peer);
                    let _ = SetFocus(Some(case.peer));
                    if GetActiveWindow() != case.peer || GetFocus() != case.peer { return None; }
                    PHASE.set("unrelated key leaves modal and edit untouched");
                    SendMessageW(case.peer, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1)));
                    SendMessageW(case.peer, WM_KEYDOWN, Some(WPARAM(VK_RETURN.0.into())), Some(LPARAM(1)));
                    if !IsWindow(Some(dialog)).as_bool() || GetWindowTextLengthW(edit) != 0 { return None; }
                    let _ = SetActiveWindow(dialog);
                    let _ = SetFocus(Some(edit));
                    PHASE.set("modal edit focus and UTF-16 delivery");
                    if GetFocus() != edit { return None; }
                    for unit in "검증 모달 📝".encode_utf16() {
                        SendMessageW(edit, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1)));
                    }
                    if GetWindowTextLengthW(edit) as usize != "검증 모달 📝".encode_utf16().count() { return None; }
                }
                let pointer = unsafe { GetWindowLongPtrW(owner, GWLP_USERDATA) } as *const WindowState;
                let state = unsafe { pointer.as_ref() }?;
                PHASE.set("context and modal decision");
                match case.choice {
                    Choice::BlockedNewTab => {
                        let tab = state.active_document_tab();
                        send_command(owner, MenuCommand::NewTab);
                        if state.active_document_tab() != tab || unsafe { GetFocus() } != edit {
                            return None;
                        }
                    }
                    Choice::StaleTab => state.change_tab_during_test_prompt(owner),
                    Choice::StaleWorkspace => {
                        let mut store = WorkspaceStore::open(&case.workspace).ok()?;
                        let name = format!("새 합성 업무 {}", store.state().revision());
                        store.apply(WorkspaceCommand::CreateWorkspace { name: &name }).ok()?;
                    }
                    _ => {}
                }
                if matches!(case.choice, Choice::Cancel | Choice::BlockedNewTab) {
                    return unsafe { PostMessageW(Some(edit), WM_KEYDOWN, WPARAM(VK_ESCAPE.0.into()), LPARAM(1)) }.ok();
                }
                let confirm = unsafe { GetDlgItem(Some(dialog), IDOK.0) }.ok()?;
                unsafe {
                    let _ = SetActiveWindow(dialog);
                    let _ = SetFocus(Some(confirm));
                    PostMessageW(Some(confirm), WM_KEYDOWN, WPARAM(VK_SPACE.0.into()), LPARAM(1)).ok()?;
                    PostMessageW(Some(confirm), WM_KEYUP, WPARAM(VK_SPACE.0.into()), LPARAM(0xC0000001u32 as isize)).ok()
                }
            })();
            OBSERVED.set(Some(found.is_some()));
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                if found.is_none() { SendMessageW(dialog, WM_CLOSE, None, None); }
            }
        }

        on_test_desktop("N020StyleDialogActivation", |_| {
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let settings = profile.ensure().unwrap();
            let views = ViewPreferencesStore::open(&settings).unwrap();
            views.save(&views.load().unwrap(), ViewPreferences::ActualSize).unwrap();
            let settings_file = settings.join("view-preferences.json");
            let settings_bytes = std::fs::read(&settings_file).unwrap();
            let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            WorkspaceStore::open(&directory).unwrap()
                .apply(WorkspaceCommand::CreateWorkspace { name: "모달 합성 업무" }).unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            state.load_view_profile(profile);
            state.enable_document_tabs(hwnd).unwrap();
            let peer = unsafe { CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("STATIC"), w!("합성 보조 창"), WS_OVERLAPPEDWINDOW,
                40, 40, 200, 100, None, None, None, None,
            ) }.unwrap();
            unsafe {
                let _ = ShowWindow(peer, SW_SHOWNOACTIVATE);
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            let mut editor = jueony_editor_native::open();
            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let version = editor.create_document().unwrap();
                let version = editor.replace_text(ReplaceText { version,
                    range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                    replacement: "본문 📝",
                }).unwrap();
                let source = editor.encode_document(version, format).unwrap();
                let path = scratch.path().join(format!("source.{extension}"));
                std::fs::write(&path, &source).unwrap();
                state.open_document_path(hwnd, path.clone());
                let tab = state.active_document_tab();
                let version = || state.preview.borrow().document_version();
                let original = version();
                let run = |choice| {
                    unsafe {
                        let _ = SetActiveWindow(hwnd);
                        let _ = SetFocus(Some(hwnd));
                    }
                    CASE.set(Some(ModalCase { peer, choice, workspace: directory.clone() }));
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x899, 30, Some(drive)) }, 0);
                    send_command(hwnd, MenuCommand::ParagraphStyleCreate);
                    unsafe { let _ = KillTimer(Some(hwnd), 0x899); }
                    assert_eq!(OBSERVED.take(), Some(true), "{}", PHASE.get());
                    assert!(unsafe { IsWindowEnabled(hwnd) }.as_bool());
                    assert_eq!(unsafe { GetFocus() }, hwnd);
                };
                shortcut(state, hwnd, VK_RIGHT.0, false, true);
                send_command(hwnd, MenuCommand::FitWidth);
                run(Choice::BlockedNewTab);
                assert_eq!(state.active_document_tab(), tab);
                assert_eq!(state.view.get().preference(), ViewPreferences::FitWidth);
                assert_eq!(version(), original);

                send_command(hwnd, MenuCommand::NewTab);
                let fresh = state.active_document_tab();
                assert_ne!(fresh, tab);
                assert!(state.preview.borrow().file_path().is_none());
                assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
                assert_eq!(unsafe { GetFocus() }, hwnd);
                send_command(hwnd, MenuCommand::CloseTab);
                assert_eq!(state.active_document_tab(), tab);
                assert_eq!(state.preview.borrow().file_path(), Some(path.as_path()));
                assert_eq!(state.view.get().preference(), ViewPreferences::FitWidth);
                assert_eq!(version(), original);
                assert_eq!(std::fs::read(&settings_file).unwrap(), settings_bytes);
                run(Choice::Cancel);
                assert_eq!(version(), original);
                run(Choice::StaleWorkspace);
                assert_eq!(version(), original);
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                assert!(state.create_document_tab(hwnd, None));
                state.cycle_document_tab(hwnd, true);
                assert_eq!(state.active_document_tab(), tab);
                run(Choice::StaleTab);
                assert_ne!(state.active_document_tab(), tab);
                send_command(hwnd, MenuCommand::CloseTab);
                assert_eq!(state.active_document_tab(), tab);
                assert_eq!(version(), original);
                run(Choice::Confirm);
                assert_eq!(version().revision, original.revision + 1);
                assert!(state.preview.borrow().capture_body_style_selection().unwrap().declarations
                    .iter().any(|(_, name)| name == "검증 모달 📝"));
                assert_eq!(std::fs::read(&path).unwrap(), source);
                println!("{extension}: owned EDIT focus, unrelated HWND key, Escape, focused confirmation button, stale workspace/tab, owner focus");
            }
            unsafe { DestroyWindow(peer).unwrap(); }
        });
    }

    #[test]
    fn n013_saved_gallery_basics_leave_spacing_color_and_next_unconfirmed() {
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use serde_json::json;

        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 기관 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = jueony_editor_native::open();
            let version = seed.create_document().unwrap();
            let (version, style) = seed.create_paragraph_style(version, 0, "기관 제목").unwrap();
            let version = seed.set_paragraph_style(version, paragraph, style).unwrap();
            let bytes = seed.encode_document(version, format).unwrap();
            let mut editor = jueony_editor_native::open();
            let version = editor.open_document(&bytes).unwrap();
            let reopened_bytes = editor.encode_document(version, format).unwrap();
            assert_eq!(editor.next_paragraph_style(version, style), Ok(Some(style)));
            let basics = editor.stored_paragraph_style_basics(version, paragraph).unwrap();
            let catalog = editor.paragraph_style_declarations(version).unwrap();
            let font_ids = editor.body_font_ids_at(version, at).unwrap();
            let fonts = std::array::from_fn::<_, 7, _>(|language| {
                editor.font_declarations(version, language).unwrap().into_iter()
                    .find(|(id, _)| *id == font_ids[language]).unwrap().1
            });
            let mut baseline = gallery_fixture::legacy_profile();
            let style_fields = &mut baseline["gallery"][0]["package"]["styles"][0];
            style_fields["char"]["fontSize"] = json!(basics.font_size);
            style_fields["char"]["bold"] = json!(basics.bold);
            style_fields["char"]["italic"] = json!(basics.italic);
            style_fields["char"]["fontFamilies"] = json!(fonts);
            style_fields["para"]["alignment"] = json!(basics.alignment);
            let read = |store: &mut WorkspaceStore, name: &str, input: &serde_json::Value| {
                let path = scratch.path().join(name);
                std::fs::write(&path, serde_json::to_vec(input).unwrap()).unwrap();
                store.preview_style_gallery(workspace.get(), &path).unwrap()
            };
            // The baseline pins the comparison fields, not the complete native definition.
            let baseline_review = read(&mut store, "basic.json", &baseline);
            for (name, field) in [("spacing.json", "spacings"), ("color.json", "textColor"), ("next.json", "next")] {
                let mut variant = baseline.clone();
                let styles = variant["gallery"][0]["package"]["styles"].as_array_mut().unwrap();
                match field {
                    "spacings" => styles[0]["char"][field][0] = json!(3),
                    "textColor" => styles[0]["char"][field] = json!("#123456"),
                    _ => {
                        let mut next = styles[0].clone();
                        next["name"] = json!("합성 다른 다음 문단");
                        next["englishName"] = json!("SyntheticNext");
                        next["next"] = json!(1);
                        styles[0]["next"] = json!(1);
                        styles.push(next);
                    }
                }
                let review = read(&mut store, name, &variant);
                assert_ne!(review.entries[0].styles[0].definition_sha256,
                    baseline_review.entries[0].styles[0].definition_sha256, "{format:?} {field}");
                let summary = super::style_gallery_text("합성 기관 업무", &review, Some(&basics), Some(&catalog), None,
                    |style, families| editor.match_paragraph_style_basics(version, style, families.each_ref().map(String::as_str)).is_ok());
                assert!(summary.contains("기본 서식·글꼴 확인 · 전체 정의 미확인"), "{format:?} {field}");
                assert!(summary.contains("번호 선언은 기관 스타일 가져오기 검토 또는 '기관 프로필 번호 선언 적용…'에서 확인한 뒤에만 배정합니다."), "{format:?} {field}");
                let marker = "다음 스타일 참조 차이";
                assert!(!summary.contains(marker), "{format:?} {field}: unknown next");
                let next_is_self = editor.next_paragraph_style(version, style).unwrap().map(|id| id == style);
                let checked = super::style_gallery_text("합성 기관 업무", &review, Some(&basics), Some(&catalog), next_is_self,
                    |style, families| editor.match_paragraph_style_basics(version, style, families.each_ref().map(String::as_str)).is_ok());
                assert_eq!(checked.contains(marker), field == "next", "{format:?} {field}");
                assert!(checked.contains("기본 서식·글꼴 확인 · 전체 정의 미확인"), "{format:?} {field}");
            }
            assert_eq!(editor.encode_document(version, format).unwrap(), reopened_bytes, "{format:?}");
        }
    }

    #[test]
    fn n013_native_gallery_preview_is_read_only() {
        on_test_desktop("N013GalleryHwpx", |_| exercise_gallery_preview(DocumentFormat::Hwpx, "document.hwpx"));
        on_test_desktop("N013GalleryHwp", |_| exercise_gallery_preview(DocumentFormat::Hwp, "document.hwp"));
    }

    fn exercise_gallery_preview(format: DocumentFormat, filename: &str) {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use jueony_editor_native::{
            user_style_shortcuts::StyleChoice,
            view_preferences::{DocumentContentFingerprint, ViewPreferencesStore},
            workspaces::{WorkspaceCommand, WorkspaceStore},
        };
        use windows::Win32::UI::WindowsAndMessaging::{ES_READONLY, GWL_STYLE, GetDlgItem, GetDlgItemTextW, IDCANCEL};

        thread_local! {
            static SEEN: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
            static EXPORT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
            static SAVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        unsafe extern "system" fn inspect(_: HWND, _: u32, _: usize, _: u32) {
            if SAVING.get() { return; }
            let title: Vec<_> = super::GALLERY_TITLE.encode_utf16().chain([0]).collect();
            let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }) else { return };
            let mut units = [0u16; 2048];
            let count = unsafe { GetDlgItemTextW(dialog, 610, &mut units) } as usize;
            let read_only = unsafe { GetDlgItem(Some(dialog), 610) }.is_ok_and(|edit|
                (unsafe { GetWindowLongPtrW(edit, GWL_STYLE) } & ES_READONLY as isize) != 0);
            let no_apply = unsafe { GetDlgItem(Some(dialog), IDOK.0) }.is_err();
            SEEN.replace(Some((String::from_utf16_lossy(&units[..count]), read_only && no_apply)));
            if EXPORT.replace(false) {
                SAVING.set(true);
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(crate::story_dialog::CHILD_ACTION.into())), None); }
                SAVING.set(false);
            }
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
        }

        {
            let root = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
            let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut store = WorkspaceStore::open(&workspace_dir).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            let id = store.state().active_workspace().unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
            let other = store.state().active_workspace().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: id }).unwrap();
            let mut editor = jueony_editor_native::open();
            let initial = editor.create_document().unwrap();
            let (initial, custom) = editor.create_paragraph_style(initial, 0, "기관 제목").unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let initial = editor.set_paragraph_style(initial, paragraph, custom).unwrap();
            let declared = editor.stored_paragraph_style_basics(initial, paragraph).unwrap();
            let direct = if declared.alignment == "right" { ParagraphAlignment::Left } else { ParagraphAlignment::Right };
            let initial = editor.set_paragraph_alignment(initial, paragraph, direct).unwrap();
            assert_eq!(editor.paragraph_alignment(initial, paragraph), Ok(direct));
            assert_eq!(editor.stored_paragraph_style_basics(initial, paragraph), Ok(declared.clone()));

            let json = root.path().join("gallery.json");
            let mut gallery = gallery_fixture::legacy_profile();
            let shape = &mut gallery["gallery"][0]["package"]["styles"][0];
            shape["char"]["fontSize"] = serde_json::json!(f64::from(declared.font_size) + 300.0);
            shape["char"]["bold"] = serde_json::json!(!declared.bold);
            shape["char"]["italic"] = serde_json::json!(declared.italic);
            shape["para"]["alignment"] = serde_json::json!(declared.alignment);
            let original = serde_json::to_vec(&gallery).unwrap();
            std::fs::write(&json, &original).unwrap();
            let expected = store.preview_style_gallery(id.get(), &json).unwrap();
            let invalid = root.path().join("invalid.json");
            std::fs::write(&invalid, b"{broken").unwrap();

            let bytes = editor.encode_document(initial, format).unwrap();
            // The existing document importer requires native style resources.
            // A valid gallery JSON must not be treated as a native style source.
            let mut scratch_editor = jueony_editor_native::open();
            let scratch_version = scratch_editor.open_document(&bytes).unwrap();
            let scratch_catalog = scratch_editor.paragraph_style_declarations(scratch_version).unwrap();
            assert!(scratch_editor.import_paragraph_style(
                scratch_version, &original, 0, "합성 가져오기 사전 검증",
            ).is_err());
            assert_eq!(scratch_editor.paragraph_style_declarations(scratch_version).unwrap(), scratch_catalog);
            assert_eq!(scratch_editor.paragraph_style(scratch_version, paragraph), Ok(custom));
            let font_ids = scratch_editor.body_font_ids_at(scratch_version, TextPosition { paragraph, byte: 0 }).unwrap();
            let fonts = std::array::from_fn::<_, 7, _>(|language| {
                scratch_editor.font_declarations(scratch_version, language).unwrap().into_iter()
                    .find(|(id, _)| *id == font_ids[language]).unwrap().1
            });
            let shape = &mut gallery["gallery"][0]["package"]["styles"][0];
            shape["char"]["fontSize"] = serde_json::json!(declared.font_size);
            shape["char"]["bold"] = serde_json::json!(declared.bold);
            shape["char"]["fontFamilies"] = serde_json::json!(fonts);
            let matching = root.path().join("matching.json");
            std::fs::write(&matching, serde_json::to_vec(&gallery).unwrap()).unwrap();
            gallery["gallery"][0]["package"]["styles"][0]["char"]["fontFamilies"][0] = serde_json::json!("Unverified Synthetic Font");
            let unverified = root.path().join("unverified.json");
            std::fs::write(&unverified, serde_json::to_vec(&gallery).unwrap()).unwrap();
            let file = root.path().join(filename);
            std::fs::write(&file, &bytes).unwrap();
            let view_dir = profile.ensure().unwrap();
            let prefs = ViewPreferencesStore::open_document(&view_dir, id, &file.canonicalize().unwrap()).unwrap();
            let content = DocumentContentFingerprint::of(&bytes);
            let mut slots = std::array::from_fn(|_| None);
            slots[2] = Some(StyleChoice { id: custom, name: "기관 제목".into() });
            prefs.save_style_shortcuts(None, content, slots.clone()).unwrap();
            let other_prefs = ViewPreferencesStore::open_document(&view_dir, other, &file.canonicalize().unwrap()).unwrap();
            let mut other_slots = std::array::from_fn(|_| None);
            other_slots[5] = slots[2].clone();
            other_prefs.save_style_shortcuts(None, content, other_slots).unwrap();
            let other_snapshot = other_prefs.load_style_shortcuts().unwrap().unwrap();
            let shortcut_snapshot = prefs.load_style_shortcuts().unwrap().unwrap();
            let workspace_before = std::fs::read(workspace_dir.join("workspaces.json")).unwrap();

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.load_view_profile(profile);
            state.open_document_path(hwnd, file.clone());
            let version = state.preview.borrow().page_with_version().unwrap().0;
            let pick = |path: &Path, cancel| {
                assert_ne!(unsafe { SetTimer(Some(hwnd), 876, 60, Some(inspect)) }, 0);
                crate::file_dialog::STYLE_GALLERY_REQUEST.set(Some((path.to_owned(), cancel)));
                send_command(hwnd, MenuCommand::PreviewStyleGallery);
                let _ = unsafe { KillTimer(Some(hwnd), 876) };
                assert!(crate::file_dialog::STYLE_GALLERY_REQUEST.take().is_none());
                SEEN.take()
            };
            assert!(pick(&json, true).is_none());
            assert!(pick(&invalid, false).is_none());
            assert!(state.preview.borrow().notice().unwrap().contains("무결성"));
            let (shown, read_only) = pick(&json, false).unwrap();
            assert!(read_only);
            let current_style = format!("현재 문단 스타일 [{custom}] 기관 제목");
            let differences = format!("프로필의 다른 기본 서식: 글자 크기 {}pt · 굵게 {}",
                f64::from(declared.font_size) / 100.0 + 3.0, if declared.bold { "꺼짐" } else { "켜짐" });
            for value in [&*expected.source_sha256, &*expected.entries[0].styles[0].definition_sha256,
                "합성 업무", "기관 제목", "AgencyTitle", "Ctrl+2: 기관 제목",
                &current_style, "같은 이름 · 다른 정의", &differences]
            {
                assert!(shown.contains(value), "missing {value} in {shown}");
            }
            assert!(!shown.contains(&format!("{differences} · 정렬")));
            assert!(shown.contains(&format!("문서 스타일 ID [{custom}] · 같은 이름의 기본 서식 차이")));
            let matched = pick(&matching, false).unwrap().0;
            assert!(matched.contains("일곱 언어 글꼴과 비교한 기본 서식 일치"));
            assert!(matched.contains(&format!("문서 스타일 ID [{custom}] · 기본 서식·글꼴 확인 · 전체 정의 미확인")));
            let unknown = pick(&unverified, false).unwrap().0;
            assert!(unknown.contains("글꼴 일치를 확인할 수 없음"));
            assert!(unknown.contains(&format!("문서 스타일 ID [{custom}] · 글꼴 참조 확인 불가")));
            let exported = root.path().join("exported.json");
            for cancel in [true, false] {
                EXPORT.set(true);
                crate::file_dialog::VIEW_BACKUP_REQUEST.set(Some((exported.clone(), cancel)));
                assert!(pick(&json, false).unwrap().1);
                assert!(crate::file_dialog::VIEW_BACKUP_REQUEST.take().is_none());
                assert_eq!(exported.exists(), !cancel);
            }
            assert_eq!(std::fs::read(exported).unwrap(), original);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
            assert!(state.preview.borrow().dirty_version().is_none());
            assert_eq!(std::fs::read(file).unwrap(), bytes);
            assert_eq!(std::fs::read(json).unwrap(), original);
            assert_eq!(std::fs::read(invalid).unwrap(), b"{broken");
            assert_eq!(std::fs::read(workspace_dir.join("workspaces.json")).unwrap(), workspace_before);
            assert_eq!(prefs.load_style_shortcuts().unwrap().unwrap(), shortcut_snapshot);
            assert_eq!(shortcut_snapshot.slots(&content), Some(&slots));
            assert_eq!(other_prefs.load_style_shortcuts().unwrap().unwrap(), other_snapshot);
        }
    }

    #[test]
    fn n013_native_restart_child() {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use windows::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus};

        if std::env::var_os("JUEONY_N013_RESTART_ROOT").is_none() { return }
        on_test_desktop("N013Restart", |_| {
            let root = std::path::PathBuf::from(std::env::var_os("JUEONY_N013_RESTART_ROOT").unwrap());
            let source = std::path::PathBuf::from(std::env::var_os("JUEONY_N013_RESTART_SOURCE").unwrap());
            let digit: u8 = std::env::var("JUEONY_N013_RESTART_DIGIT").unwrap().parse().unwrap();
            let expected: u8 = std::env::var("JUEONY_N013_RESTART_STYLE").unwrap().parse().unwrap();
            let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            window.draw_initial_frame().unwrap();
            state.load_view_profile(profile);
            state.open_document_path(hwnd, source.clone());
            let scratch = tempfile::tempdir_in(root).unwrap();
            let extension = source.extension().unwrap();
            let output = scratch.path().join("restart").with_extension(extension);
            let paragraph = Paragraph { section: 0, index: 0 };
            let mut reader = jueony_editor_native::open();
            let before = state.preview.borrow().page_with_version().unwrap().0;
            shortcut(state, hwnd, u16::from(b'0' + digit), true, false);
            if expected == 0 {
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                assert!(state.preview.borrow().notice().unwrap().contains("만료"));
            }
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(expected));
            assert_eq!(reader.paragraph(saved, paragraph), Ok("합성🙂 원문"));
            send_command(hwnd, MenuCommand::Undo);
            let output = scratch.path().join("undo").with_extension(extension);
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(0));
        });
    }

    #[test]
    fn n013_native_user_style_digits_require_confirmation_and_preserve_scope() {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::{SetActiveWindow, SetFocus},
            WindowsAndMessaging::{IDNO, IDYES},
        };

        thread_local! {
            static ANSWER: std::cell::Cell<(u8, u8, u8, bool)> = const { std::cell::Cell::new((0, 0, 0, false)) };
            static CONFIRMATION: RefCell<String> = const { RefCell::new(String::new()) };
            static SWITCH_ON_CONFIRM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        unsafe extern "system" fn reply(owner: HWND, _: u32, _: usize, _: u32) {
            let (step, digit, rows, confirm) = ANSWER.get();
            match step {
                0 => {
                    let title: Vec<_> = super::USER_STYLE_DIGIT_TITLE.encode_utf16().chain([0]).collect();
                    let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }) else { return };
                    ANSWER.set((1, digit, rows, confirm));
                    let number = [u16::from(b'0' + digit), 0];
                    unsafe {
                        let _ = SetDlgItemTextW(dialog, 610, PCWSTR(number.as_ptr()));
                        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
                    }
                }
                1 => {
                    ANSWER.set((2, digit, rows, confirm));
                    unsafe {
                        for key in std::iter::repeat_n(VK_UP, usize::from(rows)).chain([VK_RETURN]) {
                            let _ = PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(1));
                        }
                    }
                }
                2 => {
                    let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), w!("사용자 스타일 번호 확인")) }) else { return };
                    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
                    if let Ok(field) = unsafe { FindWindowExW(Some(dialog), None, w!("Static"), PCWSTR::null()) } {
                        let mut units = [0u16; 2048];
                        let count = unsafe { GetWindowTextW(field, &mut units) }.max(0) as usize;
                        CONFIRMATION.replace(String::from_utf16_lossy(&units[..count]));
                    }
                    ANSWER.set((3, digit, rows, confirm));
                    if SWITCH_ON_CONFIRM.replace(false) {
                        let pointer = unsafe { GetWindowLongPtrW(owner, GWLP_USERDATA) } as *const WindowState;
                        if let Some(state) = unsafe { pointer.as_ref() } {
                            state.change_tab_during_test_prompt(owner);
                        }
                    }
                    let button = if confirm { IDYES } else { IDNO };
                    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
                }
                _ => {}
            }
        }

        on_test_desktop("N013UserStyleShortcuts", |_| {
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, String::new);
            let state = &window.state;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            let view_dir = profile.ensure().unwrap();
            state.load_view_profile(profile);

            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let initial = editor.create_document().unwrap();
            let (initial, earlier) = editor.create_paragraph_style(initial, 0, "N013 먼저 등록한 서식").unwrap();
            let (initial, user) = editor.create_paragraph_style(initial, 0, "N013 기업 서식").unwrap();
            let initial = editor.replace_text(ReplaceText {
                version: initial, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성🙂 원문",
            }).unwrap();
            let default = editor.paragraph_style_declarations(initial).unwrap().into_iter()
                .find(|(_, name)| name == "본문").unwrap().0;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let choose = |digit, rows, confirm| {
                ANSWER.set((0, digit, rows, confirm));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 873, 100, Some(reply)) }, 0);
                send_command(hwnd, MenuCommand::UserStyleShortcuts);
                let _ = unsafe { KillTimer(Some(hwnd), 873) };
                assert_eq!(ANSWER.get().0, 3);
            };
            let press = |digit| shortcut(state, hwnd, u16::from(b'0' + digit), true, false);
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                let input = scratch.path().join(format!("source.{ext}"));
                let bytes = editor.encode_document(initial, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                let restart = |scenario: &str, digit: u8, expected: u8| {
                    let child = std::process::Command::new(std::env::current_exe().unwrap())
                        .args(["n013_native_restart_child", "--nocapture"])
                        .env("JUEONY_N013_RESTART_ROOT", scratch.path())
                        .env("JUEONY_N013_RESTART_SOURCE", &input)
                        .env("JUEONY_N013_RESTART_DIGIT", digit.to_string())
                        .env("JUEONY_N013_RESTART_STYLE", expected.to_string())
                        .output().unwrap();
                    assert!(child.status.success() && String::from_utf8_lossy(&child.stdout).contains("1 passed"),
                        "{}\n{}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
                    println!("N013 {ext} separate process: {scenario}");
                };
                state.open_document_path(hwnd, input.clone());
                let read = |label, expected| {
                    let path = scratch.path().join(format!("{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let mut reader = jueony_editor_native::open();
                    let saved = reader.open_file(path).unwrap();
                    assert_eq!(reader.paragraph_style(saved, paragraph), Ok(expected));
                    assert_eq!(reader.paragraph(saved, paragraph), Ok("합성🙂 원문"));
                };
                let before = version();
                choose(2, 2, false);
                let shown = CONFIRMATION.take();
                assert!(shown.contains(&format!("합성 업무 (ID {})", workspace.get())), "{shown}");
                assert!(shown.contains(&input.display().to_string()), "{shown}");
                assert!(shown.contains(&format!("Ctrl+2: 기본 동작 → [{user}] N013 기업 서식")), "{shown}");
                let prefs = jueony_editor_native::view_preferences::ViewPreferencesStore::open_document(
                    &view_dir, workspace, &input.canonicalize().unwrap(),
                ).unwrap();
                assert!(prefs.load_style_shortcuts().unwrap().is_none());
                assert_eq!(version(), before);
                press(2);
                read("default", default);
                send_command(hwnd, MenuCommand::Undo);
                read("default-undo", 0);
                state.open_document_path(hwnd, input.clone());

                choose(2, 3, true);
                choose(2, 2, true);
                restart("confirmed style and Undo", 2, user);
                // Reopen without restoring any digits, then rename the saved slot's style
                // before the first key press. The default style must not take over Ctrl+2.
                state.open_document_path(hwnd, input.clone());
                state.user_style_shortcuts.replace(None);
                let saved_before = prefs.load_style_shortcuts().unwrap();
                state.preview.borrow_mut().rename_body_style(user, "N013 변경된 서식").unwrap();
                let renamed = version();
                assert!(state.preview.borrow().dirty_version().is_some());
                press(2);
                assert_eq!(version(), renamed);
                assert!(state.preview.borrow().notice().unwrap().contains("만료"));
                assert_eq!(prefs.load_style_shortcuts().unwrap(), saved_before);
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                send_command(hwnd, MenuCommand::Undo);
                let undone = version();
                assert!(state.preview.borrow().stored_body_styles().unwrap().1.contains(&(user, "N013 기업 서식".into())));
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), undone, "blocked digit must not add history");
                println!("N013 {ext}: dirty renamed style reserves the unhydrated saved digit");
                state.open_document_path(hwnd, input.clone());
                choose(3, 2, true);
                let moved = prefs.load_style_shortcuts().unwrap().unwrap();
                let fingerprint = jueony_editor_native::view_preferences::DocumentContentFingerprint::of(&bytes);
                let slots = moved.slots(&fingerprint).unwrap();
                assert!(slots[2].is_none());
                assert_eq!(slots[3].as_ref().map(|choice| choice.id), Some(user));
                choose(2, 3, true);
                let original_pair = prefs.load_style_shortcuts().unwrap().unwrap();
                let pair = |snapshot: &jueony_editor_native::view_preferences::style_shortcuts::StyleShortcutSnapshot| {
                    let slots = snapshot.slots(&fingerprint).unwrap();
                    [2, 3].map(|index| slots[index].as_ref().map(|style| style.id))
                };
                assert_eq!(pair(&original_pair), [Some(earlier), Some(user)]);
                let unedited = version();
                // With two assigned digits the last rows are Swap, Reset all, Clear.
                choose(2, 3, false);
                let swap_prompt = CONFIRMATION.take();
                assert!(swap_prompt.contains(&format!("Ctrl+2: [{earlier}] N013 먼저 등록한 서식 → [{user}] N013 기업 서식")));
                assert!(swap_prompt.contains(&format!("Ctrl+3: [{user}] N013 기업 서식 → [{earlier}] N013 먼저 등록한 서식")));
                assert_eq!(prefs.load_style_shortcuts().unwrap().as_ref(), Some(&original_pair));
                choose(2, 3, true);
                let swapped = prefs.load_style_shortcuts().unwrap().unwrap();
                assert_eq!(pair(&swapped), [Some(user), Some(earlier)]);
                restart("swapped Ctrl+2 and Undo", 2, user);
                restart("swapped Ctrl+3 and Undo", 3, earlier);
                choose(2, 2, false);
                let reset_prompt = CONFIRMATION.take();
                assert!(reset_prompt.contains(&format!("Ctrl+2: [{user}] N013 기업 서식 → 기본 동작")));
                assert!(reset_prompt.contains(&format!("Ctrl+3: [{earlier}] N013 먼저 등록한 서식 → 기본 동작")));
                assert_eq!(prefs.load_style_shortcuts().unwrap().as_ref(), Some(&swapped));
                choose(2, 2, true);
                let cleared = prefs.load_style_shortcuts().unwrap().unwrap();
                assert!(cleared.slots(&fingerprint).unwrap().iter().all(Option::is_none));
                let outline = editor.paragraph_style_declarations(initial).unwrap().into_iter()
                    .find(|(_, name)| name == "개요 1").unwrap().0;
                restart("cleared Ctrl+2 restores 본문", 2, default);
                restart("cleared Ctrl+3 restores 개요 1", 3, outline);
                assert_eq!(version(), unedited);
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                choose(2, 2, true);
                press(2);
                read("custom", user);
                send_command(hwnd, MenuCommand::Undo);
                read("custom-undo", 0);
                let undone = version();
                press(2);
                assert_eq!(version(), undone);
                assert!(state.preview.borrow().notice().unwrap().contains("만료"));
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), undone);

                choose(2, 2, true);
                store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
                restart("other workspace uses default and Undo", 2, default);
                press(2);
                assert_eq!(version(), undone);
                choose(2, 2, true);
                choose(2, 1, true);
                press(2);
                read("cleared", default);
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                let mut different = jueony_editor_native::open();
                let revised = different.open_document(&bytes).unwrap();
                let next = if different.next_paragraph_style(revised, user) == Ok(Some(earlier)) { user } else { earlier };
                let revised = different.set_next_paragraph_style(revised, user, next).unwrap();
                assert_eq!(different.next_paragraph_style(revised, user), Ok(Some(next)));
                let changed = different.encode_document(revised, format).unwrap();
                let mut reopened = jueony_editor_native::open();
                let reopened_version = reopened.open_document(&changed).unwrap();
                assert_eq!(reopened.paragraph_style_declarations(reopened_version),
                    editor.paragraph_style_declarations(initial));
                assert_eq!(reopened.next_paragraph_style(reopened_version, user), Ok(Some(next)));
                std::fs::write(&input, &changed).unwrap();
                restart("same name and ID with changed definition is rejected", 2, 0);
                assert_eq!(std::fs::read(&input).unwrap(), changed);

                if format == DocumentFormat::Hwpx {
                    let first = scratch.path().join("approval-first.hwpx");
                    let second = scratch.path().join("approval-second.hwpx");
                    std::fs::write(&first, &bytes).unwrap();
                    std::fs::write(&second, &changed).unwrap();
                    let document_store = |path: &std::path::Path| {
                        jueony_editor_native::view_preferences::ViewPreferencesStore::open_document(
                            &view_dir, workspace, &path.canonicalize().unwrap(),
                        ).unwrap()
                    };
                    let first_prefs = document_store(&first);
                    let second_prefs = document_store(&second);
                    state.enable_document_tabs(hwnd).unwrap();
                    state.open_document_path(hwnd, first.clone());
                    let first_tab = state.active_document_tab().unwrap();
                    let first_version = version();
                    assert!(state.create_document_tab(hwnd, Some(second.clone())));
                    let second_tab = state.active_document_tab().unwrap();
                    let second_version = version();
                    assert_ne!(first_tab, second_tab);
                    state.cycle_document_tab(hwnd, true);
                    assert_eq!(state.active_document_tab(), Some(first_tab));

                    SWITCH_ON_CONFIRM.set(true);
                    choose(2, 2, true);
                    let shown = CONFIRMATION.take();
                    assert!(shown.contains(&first.display().to_string()), "{shown}");
                    assert!(shown.contains(&format!("[{user}] N013 기업 서식")), "{shown}");
                    assert_eq!(state.active_document_tab(), Some(second_tab));
                    assert_eq!(version(), second_version);
                    assert!(state.preview.borrow().notice().unwrap().contains("변경되었습니다"));
                    assert!(first_prefs.load_style_shortcuts().unwrap().is_none());
                    assert!(second_prefs.load_style_shortcuts().unwrap().is_none());
                    state.cycle_document_tab(hwnd, true);
                    assert_eq!(state.active_document_tab(), Some(first_tab));
                    assert_eq!(version(), first_version);
                    send_command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), first_version, "stale approval created history");
                    state.cycle_document_tab(hwnd, false);
                    assert_eq!(state.active_document_tab(), Some(second_tab));

                    choose(2, 2, true);
                    assert!(CONFIRMATION.take().contains(&second.display().to_string()));
                    assert_eq!(version(), second_version, "number assignment changed the document");
                    assert!(second_prefs.load_style_shortcuts().unwrap().is_some());
                    press(2);
                    assert_eq!(state.preview.borrow().current_body_style_id(), Some(user));
                    send_command(hwnd, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().current_body_style_id(), Some(0));
                    let undone = version();
                    send_command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), undone, "one shortcut must create one Undo unit");
                    assert_eq!(std::fs::read(first).unwrap(), bytes);
                    assert_eq!(std::fs::read(second).unwrap(), changed);
                }
            }
        });
    }

    #[test]
    fn g020_default_style_shortcut_roundtrips() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus, VK_F7};

        const KEYS: [(u8, &str); 10] = [
            (b'1', "바탕글"), (b'2', "본문"), (b'3', "개요 1"), (b'4', "개요 2"), (b'5', "개요 3"),
            (b'6', "개요 4"), (b'7', "개요 5"), (b'8', "개요 6"), (b'9', "개요 7"), (b'0', "개요 8"),
        ];
        on_test_desktop("G020Styles", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            window.draw_initial_frame().unwrap();
            let mut editor = jueony_editor_native::open();
            let scratch = tempfile::tempdir().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let neighbor = Paragraph { index: 1, ..paragraph };
            let blank = editor.create_document().unwrap();
            let (created, custom) = editor.create_paragraph_style(blank, 0, "합성 시작 스타일").unwrap();
            let text = "한🙂글";
            let at = TextPosition { paragraph, byte: 0 };
            let source = editor.paste_body(created, at, at, "한🙂글\n이웃 원문").unwrap().version;
            let source = editor.set_paragraph_style(source, paragraph, custom).unwrap();
            let caption = editor.paragraph_style_declarations(source).unwrap().into_iter()
                .find(|(_, label)| label == "캡션").unwrap().0;
            let source = editor.set_paragraph_style(source, neighbor, caption).unwrap();
            let source = editor.set_body_underline(source, TextRange { paragraph, bytes: 3..7 }, true).unwrap();
            let revision = || state.preview.borrow().text_snapshot().unwrap().version;
            let selection = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                (snapshot.caret, snapshot.anchor)
            };
            let press = |key: u8| shortcut(state, hwnd, key.into(), true, false);
            let hwpx = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
            let unusual = [
                ("missing", replace_default_style_label(&hwpx, "본문", "없는 예약 이름")),
                ("duplicate", replace_default_style_label(&hwpx, "개요 1", "본문")),
            ];

            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let bytes = editor.encode_document(source, format).unwrap();
                let mut source_reader = jueony_editor_native::open();
                let source_version = source_reader.open_document(&bytes).unwrap();
                let catalog = source_reader.paragraph_style_declarations(source_version).unwrap();
                let initial_geometry = source_reader.paragraph_geometry(source_version, paragraph).unwrap();
                let neighbor_geometry = source_reader.paragraph_geometry(source_version, neighbor).unwrap();
                for (key, name) in KEYS {
                    let matching: Vec<_> = catalog.iter().filter(|(_, label)| label == name).collect();
                    let [(expected, _)] = matching.as_slice() else { panic!("{format:?}: {name}") };
                    let input = scratch.path().join(format!("source-{key}.{ext}"));
                    std::fs::write(&input, &bytes).unwrap();
                    state.open_document_path(hwnd, input.clone());
                    let before = revision();
                    let selected = selection();
                    let mut oracle = jueony_editor_native::open();
                    let oracle_version = oracle.open_document(&bytes).unwrap();
                    let oracle_version = oracle.set_paragraph_style(oracle_version, paragraph, *expected).unwrap_or_else(|error| panic!("{format:?} {name}: {error:?}"));
                    let geometry = oracle.paragraph_geometry(oracle_version, paragraph).unwrap();

                    if key == b'2' {
                        state.file_prompt.set(true);
                        press(key);
                        state.file_prompt.set(false);
                        assert_eq!(revision(), before);
                        let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                        assert!(service.start().unwrap());
                        press(key);
                        assert_eq!(revision(), before);
                        assert_eq!(selection(), selected);
                        assert!(state.tsf_is_composing());
                        service.end().unwrap();
                        state.tsf_update(hwnd);
                    }

                    press(key);
                    let applied = revision();
                    assert_eq!(applied.revision, before.revision + 1, "{format:?}: Ctrl+{} {name}", char::from(key));
                    assert_eq!(selection(), selected);
                    press(key);
                    assert_eq!(revision(), applied);
                    let read = |label, id, geometry| {
                        let path = scratch.path().join(format!("{key}-{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                        let mut probe = jueony_editor_native::open();
                        let saved = probe.open_file(path).unwrap();
                        assert_eq!(probe.paragraph_style_declarations(saved).unwrap(), catalog);
                        assert_eq!(probe.paragraph_style(saved, paragraph), Ok(id));
                        assert_eq!(probe.paragraph_geometry(saved, paragraph), Ok(geometry));
                        assert_eq!(probe.paragraph_style(saved, neighbor), Ok(caption));
                        assert_eq!(probe.paragraph_geometry(saved, neighbor), Ok(neighbor_geometry));
                        assert_eq!(probe.paragraph(saved, neighbor), Ok("이웃 원문"));
                        assert_eq!(probe.paragraph(saved, paragraph), Ok(text));
                        assert_eq!(probe.body_underline_at(saved, TextPosition { paragraph, byte: 3 }), Ok(BodyUnderline::Single));
                    };
                    read("applied", *expected, geometry);
                    if key == b'2' {
                        assert_ne!(geometry.margin_left, initial_geometry.margin_left);
                        shortcut(state, hwnd, VK_F7.0, true, false);
                        assert_eq!(revision().revision, applied.revision + 1);
                        let mut adjusted = geometry;
                        adjusted.margin_left += 200;
                        adjusted.margin_right += 200;
                        read("g021-margin", *expected, adjusted);
                        send_command(hwnd, MenuCommand::Undo);
                        read("g021-undo", *expected, geometry);
                    }
                    send_command(hwnd, MenuCommand::Undo);
                    read("undo", custom, initial_geometry);
                    send_command(hwnd, MenuCommand::Redo);
                    read("redo", *expected, geometry);
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }

                for (label, source) in &unusual {
                    let mut seed = jueony_editor_native::open();
                    let version = seed.open_document(source).unwrap();
                    let bytes = seed.encode_document(version, format).unwrap();
                    let input = scratch.path().join(format!("{label}-input.{ext}"));
                    std::fs::write(&input, &bytes).unwrap();
                    state.open_document_path(hwnd, input.clone());
                    let original = revision();
                    let selected = selection();
                    press(b'2');
                    assert_eq!(revision(), original, "{format:?} {label}");
                    assert_eq!(selection(), selected);
                    assert!(state.preview.borrow().notice().unwrap().contains("적용할 수 없습니다"));
                    send_command(hwnd, MenuCommand::Undo);
                    assert_eq!(revision(), original);
                    let path = scratch.path().join(format!("{label}-saved.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let mut probe = jueony_editor_native::open();
                    let saved = probe.open_file(path).unwrap();
                    let declarations = probe.paragraph_style_declarations(saved).unwrap();
                    assert_eq!(declarations.iter().filter(|(_, name)| name == "본문").count(),
                        if *label == "missing" { 0 } else { 2 });
                    assert_eq!(probe.paragraph_style(saved, paragraph), Ok(custom));
                    assert_eq!(probe.paragraph_geometry(saved, paragraph), Ok(initial_geometry));
                    assert_eq!(probe.paragraph_style(saved, neighbor), Ok(caption));
                    assert_eq!(probe.paragraph_geometry(saved, neighbor), Ok(neighbor_geometry));
                    assert_eq!(probe.paragraph(saved, paragraph), Ok(text));
                    assert_eq!(probe.paragraph(saved, neighbor), Ok("이웃 원문"));
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }
            }
        });
    }

    fn replace_default_style_label(bytes: &[u8], existing: &str, replacement: &str) -> Vec<u8> {
        rewrite_style_header(bytes, |mut header| {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let mut names = xml.descendants().filter(|node| node.has_tag_name("style"))
                .filter_map(|node| node.attribute_node("name"))
                .filter(|attribute| attribute.value() == existing);
            let range = names.next().unwrap().range_value();
            assert!(names.next().is_none());
            header.replace_range(range, replacement);
            header
        })
    }

    fn rewrite_style_header(bytes: &[u8], rewrite: impl Fn(String) -> String) -> Vec<u8> {
        rewrite_style_xml(bytes, "Contents/header.xml", rewrite)
    }

    fn rewrite_style_xml(bytes: &[u8], entry_name: &str, rewrite: impl Fn(String) -> String) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
        let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            if entry.name() != entry_name {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut header = String::new();
            entry.read_to_string(&mut header).unwrap();
            let header = rewrite(header);
            output.start_file(entry.name(), SimpleFileOptions::default()).unwrap();
            output.write_all(header.as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    fn duplicate_character_style(bytes: &[u8]) -> Vec<u8> {
        rewrite_style_header(bytes, |mut header| {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let styles = xml.descendants().find(|node| node.has_tag_name("styles")).unwrap();
            let next_id = styles.children().filter(|node| node.has_tag_name("style")).count();
            let source = styles.children().find(|node| node.attribute("type") == Some("CHAR")).unwrap();
            let old_id = source.attribute("id").unwrap();
            let old_english = source.attribute("engName").unwrap();
            let old_count = styles.attribute_node("itemCnt").unwrap().range_value();
            let duplicate = header[source.range()]
                .replacen(&format!("id=\"{old_id}\""), &format!("id=\"{next_id}\""), 1)
                .replacen(&format!("engName=\"{old_english}\""), "engName=\"N012 Synthetic Alias\"", 1);
            let end = styles.children().filter(|node| node.has_tag_name("style")).last().unwrap().range().end;
            header.insert_str(end, &duplicate);
            header.replace_range(old_count, &(next_id + 1).to_string());
            header
        })
    }

    fn shape_snapshot(editor: &jueony_editor_native::Jueony, version: jueony_editor_native::DocumentVersion, style_id: u8, name: &str)
        -> (u16, [String; 5], Vec<Vec<(char, u16)>>)
    {
        use std::io::{Cursor, Read};
        use zip::ZipArchive;

        // Read the saved file first. For an HWP input, the XML projection
        // below is a separate readback of the binary style and range IDs.
        let xml_bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let mut zip = ZipArchive::new(Cursor::new(xml_bytes)).unwrap();
        let mut xml = |name: &str| {
            let mut out = String::new();
            zip.by_name(name).unwrap().read_to_string(&mut out).unwrap();
            out
        };
        let header = xml("Contents/header.xml");
        let parsed = roxmltree::Document::parse(&header).unwrap();
        let id = style_id.to_string();
        let style = parsed.descendants().find(|node| node.has_tag_name("style")
            && node.attribute("type") == Some("CHAR") && node.attribute("id") == Some(&id)).unwrap();
        assert_eq!(style.attribute("name"), Some(name));
        let shape = style.attribute("charPrIDRef").unwrap().parse().unwrap();
        let resources = ["styles", "charProperties", "paraProperties", "fontfaces", "borderFills"].map(|tag| {
            let node = parsed.descendants().find(|node| node.has_tag_name(tag)).unwrap();
            header[node.range()].to_owned()
        });
        let section = xml("Contents/section0.xml");
        let parsed = roxmltree::Document::parse(&section).unwrap();
        let paragraphs = parsed.root_element().children().filter(|node| node.has_tag_name("p")).map(|paragraph| {
            paragraph.children().filter(|node| node.has_tag_name("run")).flat_map(|run| {
                let shape = run.attribute("charPrIDRef").unwrap().parse().unwrap();
                run.children().filter(|node| node.has_tag_name("t")).flat_map(move |text| {
                    text.text().unwrap_or_default().chars().map(move |character| (character, shape))
                })
            }).collect()
        }).collect();
        (shape, resources, paragraphs)
    }

    #[test]
    fn n012_imported_character_style_ordinary_save_preserves_definition_and_range() {
        use crate::profile_directory::MACRO_TEST_PROFILE;
        use jueony_editor_native::{CharacterFormat, CharacterStyleSelection, FontSlant, FontWeight, FormatBodyText};
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);

        const IMPORTED: &str = "합성 본문 글자 스타일";
        const BUILTIN: &str = "쪽 번호";

        on_test_desktop("N012ImportedCharacterStyle", |desktop| {
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();

            let mut editor = jueony_editor_native::open();
            let body = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph: body, byte };
            let blank = editor.create_document().unwrap();
            let canonical = editor.encode_document(blank, DocumentFormat::Hwpx).unwrap();
            let source = editor.open_document(&canonical).unwrap();
            let destination = editor.open_document(&canonical).unwrap();
            let destination = editor.paste_body(destination, at(0), at(0), "앞한🙂끝\n이웃").unwrap().version;
            let destination = editor.set_body_underline(destination, TextRange { paragraph: body, bytes: 0..13 }, true).unwrap();
            let range = TextRange { paragraph: body, bytes: 3..10 };
            let reverse = CharacterStyleSelection::Body { anchor: at(10), caret: at(3) };
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let select = || {
                for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }
                assert_eq!(state.preview.borrow().capture_character_style_selection().unwrap().0, reverse);
            };

            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("portable.{ext}"));
                let source_bytes = editor.encode_document(source, format).unwrap();
                std::fs::write(&input, &source_bytes).unwrap();
                let path = scratch.path().join(format!("editable.{ext}"));
                let original = editor.encode_document(destination, format).unwrap();
                std::fs::write(&path, &original).unwrap();
                let disk_document = editor.open_document(&original).unwrap();
                let default = editor.character_style_declarations(disk_document).unwrap()[0].0;
                let paragraph_style = editor.paragraph_style(disk_document, body).unwrap();
                let (shape, _, original_runs) = shape_snapshot(&editor, disk_document, default, BUILTIN);
                assert_eq!(editor.set_body_character_format(FormatBodyText {
                    version: disk_document, range: range.clone(),
                    format: CharacterFormat { weight: Some(FontWeight::Regular), slant: Some(FontSlant::Upright) },
                }), Ok(disk_document));
                assert_eq!(shape_snapshot(&editor, disk_document, default, BUILTIN).2, original_runs);
                assert!(original_runs[0][1..3].iter().all(|(_, id)| *id != shape));
                // One stored character shape without its ID attribute.
                let char_record = |properties: &str, id: u16| {
                    let opening = format!("<hh:charPr id=\"{id}\"");
                    let start = properties.find(&opening).unwrap_or_else(|| panic!("{opening}")) + opening.len();
                    properties[start..start + properties[start..].find("</hh:charPr>").unwrap()].to_owned()
                };

                assert!(state.create_document_tab(hwnd, Some(path.clone())));
                let before = version();
                let import = |name| drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
                    path: Some(input.to_str().unwrap().to_owned()), name, name_title: IMPORT_NAME_TITLE, popup_key: None, step: 0,
                }, 3);
                import(Some(BUILTIN));
                assert_eq!(version(), before);
                import(Some(IMPORTED));
                let imported = version();
                assert_eq!(imported.revision, before.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
                select();
                operate_popup_with(hwnd, MenuCommand::CharacterStyle, Some(b'2'), Some(move_selection));
                assert_eq!(version(), imported);
                shortcut(state, hwnd, VK_LEFT.0, false, true);
                assert_eq!(state.preview.borrow().capture_character_style_selection().unwrap().0, reverse);
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'2'));
                let applied = version();
                assert_eq!(applied.revision, imported.revision + 1);
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'2'));
                assert_eq!(version(), applied);

                // Save through the bound document menu, then reopen independently.
                let mut resources = None;
                let mut undone_bytes = None;
                let mut owned_shape = None;
                for (phase, styled) in [("applied", true), ("undone", false), ("redone", true)] {
                    if phase == "undone" { send_command(hwnd, MenuCommand::Undo); }
                    if phase == "redone" { send_command(hwnd, MenuCommand::Redo); }
                    send_command(hwnd, MenuCommand::Save);
                    if phase == "undone" { undone_bytes = Some(std::fs::read(&path).unwrap()); }
                    let mut readback = jueony_editor_native::open();
                    let saved = readback.open_file(path.clone()).unwrap();
                    let styles = readback.character_style_declarations(saved).unwrap();
                    let id = styles.iter().find(|(_, name)| name == IMPORTED).unwrap().0;
                    assert_eq!(readback.paragraph_style(saved, body), Ok(paragraph_style));
                    let (imported_shape, structure, runs) = shape_snapshot(&readback, saved, id, IMPORTED);
                    let builtin_shape = shape_snapshot(&readback, saved, default, BUILTIN).0;
                    // N012: a menu import into a saved file gives the style a record of its own
                    // with the built-in style's format, so its later definition edits reach it alone.
                    assert_ne!(imported_shape, builtin_shape);
                    let properties = structure[1].as_str();
                    assert_eq!(char_record(properties, imported_shape), char_record(properties, builtin_shape));
                    assert_eq!(*owned_shape.get_or_insert(imported_shape), imported_shape);
                    let mut expected = original_runs.clone();
                    if styled {
                        for (_, shape_id) in &mut expected[0][1..3] { *shape_id = imported_shape; }
                    }
                    assert_eq!(runs, expected);
                    if let Some(baseline) = &resources { assert_eq!(&structure, baseline); }
                    else { resources = Some(structure); }
                    println!("{ext} bound Save and independent reopen: {phase}");
                }
                let owned_shape = owned_shape.unwrap();
                let mut styled_runs = original_runs.clone();
                for (_, shape_id) in &mut styled_runs[0][1..3] { *shape_id = owned_shape; }

                const RENAMED: &str = "가져온 본문 글자 스타일";
                // Undo/Redo collapsed the range at its caret, just after 앞.
                // Select 한🙂 again before checking that the rename preserves it.
                shortcut(state, hwnd, VK_LEFT.0, false, false);
                select();
                let before_rename = version();
                let style_id = state.preview.borrow().stored_character_styles().unwrap().into_iter()
                    .find(|(_, name)| name == IMPORTED).unwrap().0;
                drive_style_dialogs(hwnd, MenuCommand::CharacterStyleRename, StyleDialogAnswers {
                    path: None, name: Some(RENAMED), name_title: "글자 스타일 이름 변경", popup_key: Some(b'2'), step: 1,
                }, 3);
                assert_eq!(version().revision, before_rename.revision + 1);
                assert_eq!(state.preview.borrow().capture_character_style_selection().unwrap().0, reverse);
                for (command, name) in [(MenuCommand::Undo, IMPORTED), (MenuCommand::Redo, RENAMED)] {
                    send_command(hwnd, command);
                    send_command(hwnd, MenuCommand::Save);
                    let mut readback = jueony_editor_native::open();
                    let saved = readback.open_file(path.clone()).unwrap();
                    let styles = readback.character_style_declarations(saved).unwrap();
                    assert!(styles.iter().any(|(id, stored)| *id == style_id && stored == name));
                    assert!(!styles.iter().any(|(_, stored)| stored == if name == IMPORTED { RENAMED } else { IMPORTED }));
                    let (saved_shape, structure, runs) = shape_snapshot(&readback, saved, style_id, name);
                    assert_eq!(saved_shape, owned_shape);
                    assert_eq!(runs, styled_runs);
                    assert_eq!(readback.paragraph_style(saved, body), Ok(paragraph_style));
                    assert_eq!(&structure[1..], &resources.as_ref().unwrap()[1..]);
                }

                // A separate tab keeps the deliberately replaced binding away from Save.
                let stale_path = scratch.path().join(format!("stale.{ext}"));
                let saved = undone_bytes.unwrap();
                std::fs::write(&stale_path, &saved).unwrap();
                assert!(state.create_document_tab(hwnd, Some(stale_path.clone())));
                select();
                let stale = version();
                CHARACTER_FILE_REPLACEMENT.replace(Some((stale_path.clone(), saved.clone())));
                operate_popup_with(hwnd, MenuCommand::CharacterStyle, Some(b'1'), Some(replace_character_style_file));
                assert_eq!(version(), stale);
                assert!(state.preview.borrow().notice().unwrap().contains("대상이 변경"));
                assert_eq!(std::fs::read(stale_path).unwrap(), saved);
                assert_eq!(std::fs::read(input).unwrap(), source_bytes);
                println!("{ext} same-bytes replacement refused");
            }
        });
    }

    #[test]
    fn n012_reopened_character_style_menu_uses_repointed_shape_in_both_formats() {
        use crate::profile_directory::MACRO_TEST_PROFILE;
        use jueony_editor_native::{CharacterFormat, CharacterStyleSelection, FontWeight, FormatBodyText};

        on_test_desktop("N012RepointedCharacterStyle", |_| {
            const NAME: &str = "쪽 번호";
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();

            let mut editor = jueony_editor_native::open();
            let body = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph: body, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.paste_body(blank, at(0), at(0), "앞한🙂끝\n이웃").unwrap().version;
            let marked = editor.set_body_underline(text, TextRange { paragraph: body, bytes: 0..13 }, true).unwrap();
            let source = editor.set_body_character_format(FormatBodyText {
                version: marked, range: TextRange { paragraph: body, bytes: 0..3 },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let declarations = editor.character_style_declarations(source).unwrap();
            let (id, name) = &declarations[0];
            assert_eq!(name, NAME);
            let (old_shape, original_catalog, original_runs) = shape_snapshot(&editor, source, *id, NAME);
            let new_shape = original_runs[0][0].1;
            assert_ne!(old_shape, new_shape);
            assert!(original_runs[0][1..3].iter().all(|&(_, shape)| shape != new_shape));
            let repointed = rewrite_style_header(&editor.encode_document(source, DocumentFormat::Hwpx).unwrap(), |mut header| {
                let xml = roxmltree::Document::parse(&header).unwrap();
                let id = id.to_string();
                let reference = xml.descendants().find(|node| node.has_tag_name("style")
                    && node.attribute("type") == Some("CHAR") && node.attribute("id") == Some(id.as_str()))
                    .unwrap().attribute_node("charPrIDRef").unwrap();
                assert_eq!(reference.value().parse::<u16>().unwrap(), old_shape);
                let range = reference.range_value();
                header.replace_range(range, &new_shape.to_string());
                header
            });
            let repointed = editor.open_document(&repointed).unwrap();
            let (shape, catalog, runs) = shape_snapshot(&editor, repointed, *id, NAME);
            assert_eq!(shape, new_shape);
            assert_eq!(&catalog[1..], &original_catalog[1..]);
            assert_eq!(runs, original_runs);
            let mut expected = original_runs.clone();
            for (_, shape) in &mut expected[0][1..3] {
                *shape = new_shape;
            }

            let revision = || state.preview.borrow().document_version();
            let select = || {
                for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }
                assert_eq!(state.preview.borrow().capture_character_style_selection().unwrap().0,
                    CharacterStyleSelection::Body { anchor: at(10), caret: at(3) });
            };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let path = scratch.path().join(format!("source.{ext}"));
                let old_bytes = editor.encode_document(source, format).unwrap();
                let new_bytes = editor.encode_document(repointed, format).unwrap();
                assert_ne!(old_bytes, new_bytes);
                let old_document = editor.open_document(&old_bytes).unwrap();
                let (shape, _, runs) = shape_snapshot(&editor, old_document, *id, NAME);
                assert_eq!((shape, runs), (old_shape, original_runs.clone()));
                std::fs::write(&path, &old_bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                select();
                let before = revision();
                CHARACTER_FILE_REPLACEMENT.replace(Some((path.clone(), new_bytes.clone())));
                operate_popup_with(hwnd, MenuCommand::CharacterStyle, Some(b'1'), Some(replace_character_style_file));
                assert!(CHARACTER_FILE_REPLACEMENT.take().is_none());
                assert_eq!(revision(), before);
                assert!(state.preview.borrow().notice().unwrap().contains("대상이 변경"));
                assert_eq!(std::fs::read(&path).unwrap(), new_bytes);

                let actual = editor.open_document(&new_bytes).unwrap();
                assert_eq!(editor.character_style_declarations(actual).unwrap(), declarations);
                let (shape, resources, unchanged) = shape_snapshot(&editor, actual, *id, NAME);
                assert_eq!((shape, unchanged), (new_shape, original_runs.clone()));
                let para_style = editor.paragraph_style(actual, body).unwrap();
                state.open_document_path(hwnd, path.clone());
                select();
                let reopened = revision();
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'1'));
                assert_eq!(revision().revision, reopened.revision + 1);
                assert_eq!(std::fs::read(&path).unwrap(), new_bytes);
                for (undo, wanted) in [(false, &expected), (true, &original_runs)] {
                    if undo { send_command(hwnd, MenuCommand::Undo); }
                    send_command(hwnd, MenuCommand::Save);
                    let mut saved = jueony_editor_native::open();
                    let readback = saved.open_file(path.clone()).unwrap();
                    assert_eq!(saved.character_style_declarations(readback).unwrap(), declarations);
                    assert_eq!(saved.paragraph_style(readback, body), Ok(para_style));
                    let (shape, catalog, ranges) = shape_snapshot(&saved, readback, *id, NAME);
                    assert_eq!(shape, new_shape);
                    assert_eq!(catalog, resources);
                    assert_eq!(&ranges, wanted);
                }
                let undone = revision();
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), undone);
                assert_eq!(std::fs::read(path.with_extension("displaced")).unwrap(), old_bytes);
            }
            MACRO_TEST_PROFILE.set(None);
        });
    }

    #[test]
    fn n012_native_body_character_style_keeps_exact_stored_shape_and_undo() {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
        use jueony_editor_native::{CharacterStyleSelection, DocumentError};

        crate::window::window_tabs_test::on_worker_desktop("n012_native_body_character_style_keeps_exact_stored_shape_and_undo", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let mut editor = jueony_editor_native::open();
            let body = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph: body, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.paste_body(blank, at(0), at(0), "앞한🙂끝\n이웃").unwrap().version;
            let marked = editor.set_body_underline(text, TextRange { paragraph: body, bytes: 0..13 }, true).unwrap();
            let duplicate = duplicate_character_style(&editor.encode_document(marked, DocumentFormat::Hwpx).unwrap());
            let marked = editor.open_document(&duplicate).unwrap();
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let reverse = CharacterStyleSelection::Body { anchor: at(10), caret: at(3) };

            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("source.{ext}"));
                let bytes = editor.encode_document(marked, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                let mut probe = jueony_editor_native::open();
                let source = probe.open_file(input.clone()).unwrap();
                let declarations = probe.character_style_declarations(source).unwrap();
                let [(alias_id, alias_name), (style_id, name)] = declarations.as_slice()
                    else { panic!("{format:?}: {declarations:?}") };
                assert_ne!(alias_id, style_id);
                assert_eq!(alias_name, name);
                assert_eq!(name, "쪽 번호");
                assert_eq!(probe.apply_character_style(source, reverse.clone(), 0), Err(DocumentError::InvalidRange));
                let (style_shape, resources, original) = shape_snapshot(&probe, source, *style_id, "쪽 번호");
                assert_eq!(shape_snapshot(&probe, source, *alias_id, "쪽 번호").0, style_shape);
                assert!(resources[0].contains("engName=\"N012 Synthetic Alias\""));
                let mut wanted = original.clone();
                assert_eq!(wanted[0].iter().map(|&(character, _)| character).collect::<String>(), "앞한🙂끝");
                assert_eq!(wanted[1].iter().map(|&(character, _)| character).collect::<String>(), "이웃");
                assert!(wanted[0][1..3].iter().all(|&(_, id)| id != style_shape));
                for (_, id) in &mut wanted[0][1..3] {
                    *id = style_shape;
                }

                state.open_document_path(hwnd, input.clone());
                unsafe {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow(hwnd);
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd));
                    assert_eq!(windows::Win32::UI::Input::KeyboardAndMouse::GetFocus(), hwnd);
                }
                for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }
                let selection = || state.preview.borrow().capture_character_style_selection().unwrap().0;
                assert_eq!(selection(), reverse);
                let before = revision();
                operate_popup(hwnd, MenuCommand::CharacterStyle, None);
                assert_eq!(revision(), before);
                assert_eq!(selection(), reverse);
                operate_popup_with(hwnd, MenuCommand::CharacterStyle, Some(b'1'), Some(move_selection));
                assert_eq!(revision(), before);
                shortcut(state, hwnd, VK_LEFT.0, false, true);
                assert_eq!(selection(), reverse);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), before);
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'2'));
                let applied = revision();
                assert_eq!(applied.revision, before.revision + 1);
                assert_eq!(selection(), reverse);
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'1'));
                assert_eq!(revision(), applied);

                let check = |path, expected| {
                    let mut reader = jueony_editor_native::open();
                    let reopened = reader.open_file(path).unwrap();
                    assert_eq!(reader.paragraph_style(reopened, body), probe.paragraph_style(source, body));
                    assert_eq!(reader.character_style_declarations(reopened).unwrap(), declarations);
                    let (read_style, read_resources, read_ranges) = shape_snapshot(&reader, reopened, *style_id, "쪽 번호");
                    assert_eq!((read_style, read_resources), (style_shape, resources.clone()));
                    assert_eq!(&read_ranges, expected);
                };
                let save_probe = |label: &str| {
                    let path = scratch.path().join(format!("{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    path
                };
                check(save_probe("applied"), &wanted);
                send_command(hwnd, MenuCommand::Undo);
                check(save_probe("undo"), &original);
                let restored = revision();
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), restored);

                send_command(hwnd, MenuCommand::Redo);
                assert_eq!(revision().revision, restored.revision + 1);
                let copy = scratch.path().join(format!("save-as.{ext}"));
                FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
                send_command(hwnd, MenuCommand::SaveAs);
                assert!(FORM_SAVE_REQUEST.take().is_none());
                check(copy, &wanted);
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }
        });
    }

    #[test]
    fn native_character_style_menu_round_trips_body_and_nested_reverse_ranges() {
        use jueony_editor_native::{CharacterStyleSelection, Jueony};
        use jueony_editor_native::view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMenuState, GetSubMenu, MF_BYCOMMAND, WM_INITMENUPOPUP,
        };
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_F5;

        const NESTED: &str = "중첩 셀🙂";
        fn narrow_nested(hwnd: HWND) {
            let owner = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
            owner.preview.borrow_mut().extend_cell_view(1, 0);
        }

        fn nested_fonts(editor: &Jueony, version: jueony_editor_native::DocumentVersion) -> Vec<String> {
            let count = editor.page_layout(version, 0..0).unwrap().total_pages;
            let layout = editor.page_layout(version, 0..count).unwrap();
            let characters: Vec<_> = layout.pages.iter().flat_map(|page| &page.text)
                .flat_map(|run| run.text.chars().map(|ch| (ch, run.font_family.as_str()))).collect();
            characters.windows(NESTED.chars().count())
                .find(|run| run.iter().map(|(ch, _)| *ch).eq(NESTED.chars())).unwrap()
                .iter().map(|(_, font)| (*font).to_owned()).collect()
        }

        on_test_desktop("CharacterStyleMenu", |desktop| {
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(
                desktop: windows::Win32::Foundation::HANDLE,
            ) -> windows::core::BOOL);
            assert!(unsafe { SetThreadDesktop(windows::Win32::Foundation::HANDLE(desktop as _)) }.as_bool());
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let edit_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
            let available = || {
                unsafe { SendMessageW(hwnd, WM_INITMENUPOPUP, Some(WPARAM(edit_menu.0.addr())), Some(LPARAM(0))) };
                let flags = unsafe { GetMenuState(edit_menu, MenuCommand::CharacterStyle as u32, MF_BYCOMMAND) };
                assert_ne!(flags, u32::MAX);
                flags & 3 == 0
            };
            let selection = |step: &str| state.preview.borrow().capture_character_style_selection().expect(step).0;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let body = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph: body, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.paste_body(blank, at(0), at(0), "앞한🙂끝\n이웃").unwrap().version;
            let marked = editor.set_body_underline(text, TextRange { paragraph: body, bytes: 0..13 }, true).unwrap();
            let nested = editor.open_document(include_bytes!("../tests/fixtures/nested-cell-state.hwpx")).unwrap();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let body_path = scratch.path().join(format!("body.{ext}"));
                let body_bytes = editor.encode_document(marked, format).unwrap();
                std::fs::write(&body_path, &body_bytes).unwrap();
                state.open_document_path(hwnd, body_path.clone());
                assert!(!available());
                for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }
                assert!(available());
                let reverse = CharacterStyleSelection::Body { anchor: at(10), caret: at(3) };
                assert_eq!(selection("body reverse selection"), reverse);
                let start = version();
                operate_popup(hwnd, MenuCommand::CharacterStyle, None);
                assert_eq!(version(), start);
                assert_eq!(selection("body selection after cancellation"), reverse);
                operate_popup_with(hwnd, MenuCommand::CharacterStyle, Some(b'1'), Some(move_selection));
                assert_eq!(version(), start);
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                shortcut(state, hwnd, VK_LEFT.0, false, true);
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'1'));
                assert_eq!(version().revision, start.revision + 1);
                assert_eq!(selection("body selection after applying"), reverse);
                let original_body = editor.open_document(&body_bytes).unwrap();
                let recheck_body = |editor: &mut Jueony, label, expected| {
                    let path = scratch.path().join(format!("body-{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let saved = editor.open_file(path).unwrap();
                    assert_eq!(editor.body_underline_at(saved, at(0)), Ok(BodyUnderline::Single));
                    assert_eq!(editor.body_underline_at(saved, at(3)), Ok(expected));
                    assert_eq!(editor.body_underline_at(saved, at(6)), Ok(expected));
                    assert_eq!(editor.body_underline_at(saved, at(10)), Ok(BodyUnderline::Single));
                    assert_eq!(editor.paragraph(saved, Paragraph { index: 1, ..body }), Ok("이웃"));
                    assert_eq!(editor.paragraph_style(saved, body), editor.paragraph_style(original_body, body));
                };
                recheck_body(&mut editor, "applied", BodyUnderline::Off);
                send_command(hwnd, MenuCommand::Undo);
                recheck_body(&mut editor, "undo", BodyUnderline::Single);
                assert!(std::fs::read(body_path).unwrap() == body_bytes);

                let nested_path = scratch.path().join(format!("nested.{ext}"));
                let nested_bytes = editor.encode_document(nested, format).unwrap();
                std::fs::write(&nested_path, &nested_bytes).unwrap();
                state.open_document_path(hwnd, nested_path.clone());
                let original = editor.open_document(&nested_bytes).unwrap();
                let fonts = nested_fonts(&editor, original);
                let root = (0..8).find_map(|index| editor.tables(original, Paragraph { section: 0, index })
                    .ok()?.into_iter().next()).unwrap();
                let table = CellTablePath::new(root, &[
                    NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
                    NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
                ]).unwrap();
                let resolver = editor.cell_view_resolver(original).unwrap();
                let cell = CellCoordinate { row: 0, column: 0 };
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let view = state.view.get().page(width, height, state.preview.borrow().sheet());
                let scale = f64::from(dpi(hwnd)) / 96.0;
                let caret = resolver.caret(&table, CellViewLocation::Caret { cell, paragraph: 0, byte: 0 }).unwrap();
                let x = ((f64::from(view.left) + (caret.x + 1.0) * f64::from(view.zoom)) * scale).round() as u16
                    + state.document_client_left(hwnd) as u16;
                let y = ((f64::from(view.top) + (caret.y + caret.height / 2.0) * f64::from(view.zoom)) * scale).round() as u16
                    + state.tab_height.get() as u16;
                let first = LPARAM(((y as isize) << 16) | x as isize);
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(first));
                    SendMessageW(hwnd, WM_LBUTTONUP, None, Some(first));
                }
                assert!(state.preview.borrow().cell_view_active());
                assert!(!available());
                shortcut(state, hwnd, VK_F5.0, false, false);
                assert!(!available());
                shortcut(state, hwnd, VK_F5.0, false, false);
                for _ in NESTED.chars() { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }
                assert!(available());
                assert!(!state.preview.borrow().cell_view_overlay().1.is_empty());
                let reverse = selection("nested reverse keyboard selection");
                assert!(matches!(&reverse, CharacterStyleSelection::NestedCell { anchor, caret, .. }
                    if *anchor == NESTED.len() && *caret == "중첩 ".len()));
                let start = version();
                operate_popup(hwnd, MenuCommand::CharacterStyle, None);
                assert_eq!(version(), start);
                assert_eq!(selection("nested selection after cancellation"), reverse);
                operate_popup_with(hwnd, MenuCommand::CharacterStyle, Some(b'1'), Some(narrow_nested));
                assert_eq!(version(), start);
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                assert_ne!(selection("nested stale selection"), reverse);
                {
                    let mut preview = state.preview.borrow_mut();
                    let style = preview.capture_character_style_selection().unwrap().1[0].0;
                    assert_eq!(
                        preview.apply_character_style_selection(reverse.clone(), style),
                        Err(jueony_editor_native::DocumentError::InvalidRange),
                    );
                }
                assert_eq!(version(), start);
                shortcut(state, hwnd, VK_LEFT.0, false, true);
                operate_popup(hwnd, MenuCommand::CharacterStyle, Some(b'1'));
                assert_eq!(version().revision, start.revision + 1);
                assert_eq!(selection("nested selection after applying"), reverse);
                let save_nested = |editor: &mut Jueony, label| {
                    let path = scratch.path().join(format!("nested-{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let saved = editor.open_file(path).unwrap();
                    let CharacterStyleSelection::NestedCell { address, .. } = &reverse else { unreachable!() };
                    assert_eq!(editor.nested_cell_text(saved, address), Ok(NESTED));
                    nested_fonts(editor, saved)
                };
                let styled = save_nested(&mut editor, "applied");
                assert_eq!(styled[..3], fonts[..3]);
                assert_ne!(styled[3], fonts[3]);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(save_nested(&mut editor, "undo"), fonts);
                let restored = version();
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), restored);
                assert!(std::fs::read(nested_path).unwrap() == nested_bytes);
                println!("{ext}: stale range rejected, exact nested style round-tripped, original preserved, one Undo");
            }
        });
    }

    #[test]
    fn native_next_paragraph_style_enter_and_history_roundtrip() {
        use jueony_editor_native::DocumentError;

        on_test_desktop("NextParagraphStyle", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { section: 0, index: 1 };
            let third = Paragraph { section: 0, index: 2 };
            let text = "한🙂글";
            let blank = editor.create_document().unwrap();
            let catalog = editor.paragraph_style_declarations(blank).unwrap();
            let style = |name| catalog.iter().find(|(_, label)| label == name).unwrap().0;
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: text,
            }).unwrap();
            let version = editor.split_paragraph(version, TextPosition { paragraph: first, byte: text.len() }).unwrap().version;
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "옆 원문",
            }).unwrap();
            let (version, title) = editor.create_paragraph_style(version, style("본문"), "앞 문단").unwrap();
            let (version, body) = editor.create_paragraph_style(version, style("머리말"), "뒤 문단").unwrap();
            let version = editor.set_paragraph_style(version, first, title).unwrap();
            let version = editor.set_paragraph_alignment(version, first, ParagraphAlignment::Center).unwrap();
            let version = editor.set_body_underline(version, TextRange { paragraph: first, bytes: 3..7 }, true).unwrap();
            for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let starting = editor.encode_document(version, format).unwrap();
                let opened = editor.open_document(&starting).unwrap();
                assert_eq!(editor.next_paragraph_style(opened, title), Ok(Some(title)));
                assert_eq!(editor.set_next_paragraph_style(opened, title, u8::MAX), Err(DocumentError::InvalidRange));
                assert_eq!(editor.set_next_paragraph_style(opened, 0, body), Err(DocumentError::Unsupported));
                let linked = editor.set_next_paragraph_style(opened, title, body).unwrap();
                assert_eq!(linked.revision, opened.revision + 1);
                assert_eq!(editor.set_next_paragraph_style(linked, title, body), Ok(linked));
                assert_eq!(editor.set_next_paragraph_style(opened, title, title), Err(DocumentError::StaleVersion));
                let undone = editor.undo(linked).unwrap();
                assert_eq!(editor.next_paragraph_style(undone, title), Ok(Some(title)));
                assert_eq!(editor.paragraph(undone, first), Ok(text));
                let redone = editor.redo(undone).unwrap();
                let normal = editor.set_next_paragraph_style(redone, body, 0).unwrap();
                assert_eq!(editor.next_paragraph_style(normal, body), Ok(Some(0)));
                let cycle = editor.set_next_paragraph_style(normal, body, title).unwrap();
                let bytes = editor.encode_document(cycle, format).unwrap();
                let next_geometry = {
                    let probe = editor.open_document(&bytes).unwrap();
                    assert_eq!(editor.next_paragraph_style(probe, title), Ok(Some(body)));
                    assert_eq!(editor.next_paragraph_style(probe, body), Ok(Some(title)));
                    let applied = editor.set_paragraph_style(probe, second, body).unwrap();
                    editor.paragraph_geometry(applied, second).unwrap()
                };
                for (label, moves, expected_prefix, expected_suffix, expected_style) in [
                    ("end", 3, text, "", body),
                    ("middle", 2, "한🙂", "글", title),
                ] {
                    let input = scratch.path().join(format!("source-{label}.{ext}"));
                    std::fs::write(&input, &bytes).unwrap();
                    state.open_document_path(hwnd, input.clone());
                    for _ in 0..moves {
                        shortcut(state, hwnd, VK_RIGHT.0, false, false);
                    }
                    let revision = || state.preview.borrow().page_with_version().unwrap().0;
                    let before = revision();
                    unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(13)), Some(LPARAM(1))) };
                    assert_eq!(revision().revision, before.revision + 1);
                    {
                        let preview = state.preview.borrow();
                        let caret = preview.paragraph_snapshot().unwrap();
                        assert_eq!((caret.paragraph, caret.caret), (second, 0));
                    }
                    let verify = |editor: &mut jueony_editor_native::Jueony, step, split| {
                        let output = scratch.path().join(format!("{label}-{step}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let saved = editor.open_file(output).unwrap();
                        assert_eq!(editor.paragraph_style(saved, first), Ok(title));
                        assert_eq!(editor.paragraph_alignment(saved, first), Ok(ParagraphAlignment::Center));
                        assert_eq!(editor.body_underline_at(saved, TextPosition { paragraph: first, byte: 3 }), Ok(BodyUnderline::Single));
                        assert_eq!(editor.paragraph(saved, first), Ok(if split { expected_prefix } else { text }));
                        if split {
                            assert_eq!(editor.paragraph(saved, second), Ok(expected_suffix));
                            assert_eq!(editor.paragraph_style(saved, second), Ok(expected_style));
                            if expected_style == body {
                                assert_eq!(editor.paragraph_geometry(saved, second), Ok(next_geometry));
                            }
                        }
                        assert_eq!(editor.paragraph(saved, if split { third } else { second }), Ok("옆 원문"));
                        assert_eq!(editor.next_paragraph_style(saved, title), Ok(Some(body)));
                    };
                    verify(&mut editor, "applied", true);
                    send_command(hwnd, MenuCommand::Undo);
                    verify(&mut editor, "undo", false);
                    send_command(hwnd, MenuCommand::Redo);
                    verify(&mut editor, "redo", true);
                    assert!(std::fs::read(input).unwrap() == bytes);
                }
            }
        });
    }

    fn rows_for_last_paragraph_style(
        editor: &jueony_editor_native::Jueony, version: jueony_editor_native::DocumentVersion,
    ) -> u8 {
        u8::try_from(editor.character_style_declarations(version).unwrap().len() + 1).unwrap()
    }

    struct StyleDialogAnswers {
        path: Option<String>,
        name: Option<&'static str>,
        name_title: &'static str,
        popup_key: Option<u8>,
        step: u8,
    }

    thread_local! {
        static STYLE_DIALOG_ANSWERS: RefCell<Option<StyleDialogAnswers>> = const { RefCell::new(None) };
        static STYLE_ORDER_BUTTON: std::cell::Cell<Option<u16>> = const { std::cell::Cell::new(None) };
        static STYLE_ORDER_ROWS_FROM_END: std::cell::Cell<u8> = const { std::cell::Cell::new(1) };
        static STYLE_ORDER_REJECTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        // Buttons to press, in order, on the manager each time it reopens after a move.
        static STYLE_ORDER_CHAIN: RefCell<std::collections::VecDeque<u16>> = const { RefCell::new(std::collections::VecDeque::new()) };
        // The label of every manager that reopened after a move.
        static STYLE_ORDER_REOPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static STYLE_DIALOG_INITIAL: RefCell<String> = const { RefCell::new(String::new()) };
        static STYLE_DIALOG_CONTEXT: RefCell<String> = const { RefCell::new(String::new()) };
        static STYLE_DIALOG_BEFORE_REPLY: std::cell::Cell<Option<fn(HWND)>> = const { std::cell::Cell::new(None) };
        static IMPORT_SOURCE_CHANGE: RefCell<Option<(PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
        static IMPORT_WRITABLE_SOURCE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
        static IMPORT_WRITER: RefCell<Option<std::fs::File>> = const { RefCell::new(None) };
        static CHARACTER_FILE_REPLACEMENT: RefCell<Option<(PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
        static RENAME_CONFIRM: std::cell::Cell<Option<(bool, Option<fn(HWND)>)>> = const { std::cell::Cell::new(None) };
        static PORTABLE_IMPORT_CONFIRM: std::cell::Cell<Option<(bool, Option<fn(HWND)>)>> = const { std::cell::Cell::new(None) };
    }

    fn replace_character_style_file(_: HWND) {
        if let Some((path, bytes)) = CHARACTER_FILE_REPLACEMENT.take() {
            let old = path.with_extension("displaced");
            if old.exists() { std::fs::remove_file(&old).unwrap(); }
            std::fs::rename(&path, old).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }

    unsafe extern "system" fn answer_style_dialog(owner: HWND, _: u32, _: usize, _: u32) {
        let confirmation = if RENAME_CONFIRM.get().is_some() {
            Some((&RENAME_CONFIRM, w!("문단 스타일 이름 변경 확인")))
        } else if PORTABLE_IMPORT_CONFIRM.get().is_some() {
            Some((&PORTABLE_IMPORT_CONFIRM, w!("JSON 스타일 가져오기 확인")))
        } else {
            None
        };
        if let Some((answer, title)) = confirmation {
            if let Ok(dialog) = unsafe { FindWindowExW(None, None, w!("#32770"), title) } {
                let (accept, before) = answer.take().unwrap();
                if let Some(before) = before { before(owner); }
                let button = if accept { IDOK.0 as usize } else { 2 };
                unsafe {
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button)), None);
                    if accept {
                        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button)), None);
                    }
                }
                return;
            }
        }
        // G038: after an order move the manager reopens on the moved style. A scripted command
        // makes one move, so the reopened manager gets the next chained button or is closed.
        if STYLE_DIALOG_ANSWERS.with(|answers| answers.borrow().as_ref().is_some_and(|answer| {
            answer.step >= 3 && answer.name_title == super::RENAME_STYLE_TITLE
        })) {
            let title: Vec<_> = super::RENAME_STYLE_TITLE.encode_utf16().chain([0]).collect();
            if let Ok(manager) = unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) } {
                let mut label = [0u16; 256];
                let length = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(manager, 609, &mut label) };
                STYLE_ORDER_REOPENED.with(|seen| seen.borrow_mut().push(String::from_utf16_lossy(&label[..length as usize])));
                let next = STYLE_ORDER_CHAIN.with(|chain| chain.borrow_mut().pop_front());
                unsafe {
                    match next {
                        Some(button) => { SendMessageW(manager, WM_COMMAND, Some(WPARAM(button.into())), None); }
                        None => { SendMessageW(manager, WM_CLOSE, None, None); }
                    }
                }
                return;
            }
        }
        let action = STYLE_DIALOG_ANSWERS.with(|answers| {
            let mut answers = answers.borrow_mut();
            let answer = answers.as_mut()?;
            if answer.step == 1 {
                answer.step = 2;
                unsafe {
                    if let Some(key) = answer.popup_key {
                        let _ = PostMessageW(Some(owner), WM_CHAR, WPARAM(key.into()), LPARAM(1));
                    } else {
                        let rows = STYLE_ORDER_ROWS_FROM_END.replace(1);
                        for key in std::iter::repeat_n(VK_UP, rows.into()).chain([VK_RETURN]) {
                            let _ = PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(1));
                        }
                    }
                }
                return None;
            }
            let (title, value) = match answer.step {
                0 => (IMPORT_PATH_TITLE, answer.path.clone()),
                2 => (answer.name_title, answer.name.map(str::to_owned)),
                _ => return None,
            };
            let title: Vec<_> = title.encode_utf16().chain([0]).collect();
            let dialog = unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }.ok()?;
            answer.step += 1;
            Some((dialog, value))
        });
        let Some((window, value)) = action else { return };
        if STYLE_DIALOG_ANSWERS.with(|answers| answers.borrow().as_ref().is_some_and(|answer| {
            answer.step == 3 && answer.name_title == IMPORT_NAME_TITLE
        })) {
            if let Some((path, bytes)) = IMPORT_SOURCE_CHANGE.take() {
                std::fs::write(path, bytes).expect("replace synthetic source during style name confirmation");
            }
            if let Some(path) = IMPORT_WRITABLE_SOURCE.take() {
                let writer = std::fs::OpenOptions::new().write(true).open(path)
                    .expect("hold a synthetic source open for writing during import");
                assert!(IMPORT_WRITER.replace(Some(writer)).is_none());
            }
            replace_character_style_file(owner);
        }
        let mut initial = [0u16; 256];
        let len = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(window, 610, &mut initial) };
        STYLE_DIALOG_INITIAL.replace(String::from_utf16_lossy(&initial[..len as usize]));
        let len = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(window, 609, &mut initial) };
        STYLE_DIALOG_CONTEXT.replace(String::from_utf16_lossy(&initial[..len as usize]));
        if let Some(callback) = STYLE_DIALOG_BEFORE_REPLY.take() {
            callback(owner);
        }
        unsafe {
            if let Some(button) = STYLE_ORDER_BUTTON.take() {
                use windows::Win32::UI::{
                    Controls::{EM_GETSEL, EM_SETSEL},
                    Input::KeyboardAndMouse::IsWindowEnabled,
                    WindowsAndMessaging::GetDlgItem,
                };
                let edit = GetDlgItem(Some(window), 610).ok();
                if let Some(edit) = edit {
                    SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(1)));
                }
                if !GetDlgItem(Some(window), button.into()).is_ok_and(|handle| IsWindowEnabled(handle).as_bool()) {
                    STYLE_ORDER_REJECTED.set(true);
                    SendMessageW(window, WM_CLOSE, None, None);
                    return;
                }
                SendMessageW(window, WM_COMMAND, Some(WPARAM(button.into())), None);
                let mut reason = [0u16; 256];
                let length = windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(window, 611, &mut reason);
                if length > 0 {
                    let mut after = [0u16; 256];
                    let len = windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(window, 610, &mut after);
                    let selection_stayed = edit.is_some_and(|edit| SendMessageW(edit, EM_GETSEL, None, None).0 == 0x10000);
                    let name_stayed = String::from_utf16_lossy(&after[..len as usize])
                        == STYLE_DIALOG_INITIAL.with(|value| value.borrow().clone());
                    STYLE_ORDER_REJECTED.set(selection_stayed && name_stayed);
                    eprintln!("G038 action {button} rejected: {}", String::from_utf16_lossy(&reason[..length as usize]));
                    SendMessageW(window, WM_CLOSE, None, None);
                }
                return;
            }
            if let Some(value) = value {
                let value: Vec<_> = value.encode_utf16().chain([0]).collect();
                if SetDlgItemTextW(window, 610, PCWSTR(value.as_ptr())).is_ok() {
                    SendMessageW(window, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
                } else {
                    SendMessageW(window, WM_CLOSE, None, None);
                }
            } else {
                SendMessageW(window, WM_CLOSE, None, None);
            }
        }
    }

    fn import_portable_style_via_menu(hwnd: HWND, path: &Path, accept: bool) {
        use crate::file_dialog::modal_test::VIEW_BACKUP_REQUEST;

        VIEW_BACKUP_REQUEST.set(Some((path.to_owned(), false)));
        PORTABLE_IMPORT_CONFIRM.set(Some((accept, None)));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 872, 100, Some(answer_style_dialog)) }, 0);
        send_command(hwnd, MenuCommand::ImportPortableParagraphStyles);
        let _ = unsafe { KillTimer(Some(hwnd), 872) };
        assert!(VIEW_BACKUP_REQUEST.take().is_none());
        assert!(PORTABLE_IMPORT_CONFIRM.take().is_none(), "missing import confirmation: {path:?}");
    }

    fn import_via_menu(hwnd: HWND, path: Option<&Path>, name: Option<&'static str>, steps: u8) {
        drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
            path: path.map(|path| path.to_str().unwrap().to_owned()), name,
            name_title: IMPORT_NAME_TITLE, popup_key: Some(b'1'), step: 0,
        }, steps);
    }

    fn drive_style_dialogs(hwnd: HWND, command: MenuCommand, answers: StyleDialogAnswers, steps: u8) {
        let path = answers.path.clone();
        STYLE_DIALOG_ANSWERS.with(|slot| slot.replace(Some(answers)));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 872, 100, Some(answer_style_dialog)) }, 0);
        send_command(hwnd, command);
        let _ = unsafe { KillTimer(Some(hwnd), 872) };
        let finished = STYLE_DIALOG_ANSWERS.with(|answers| answers.take()).unwrap().step;
        let owner = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        assert_eq!(finished, steps, "{path:?}: {:?}", owner.preview.borrow().notice());
    }

    #[test]
    #[ignore = "requires wrapper-generated synthetic fixtures and an isolated Win32 desktop"]
    fn n011_character_transfer_win32_with_dotted_target() {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
        use crate::profile_directory::MACRO_TEST_PROFILE;
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        on_test_desktop("N011CharacterTransfer", |desktop| {
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let mut editor = jueony_editor_native::open();
            let fixtures = PathBuf::from(std::env::var_os("JUEONY_N011_SYNTHETIC_FIXTURES").expect("generate synthetic fixtures with the wrapper test"));
            let paragraph = Paragraph { section: 0, index: 0 };
            let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
            for (_, from_ext) in formats {
                let source_bytes = std::fs::read(fixtures.join(format!("source.{from_ext}"))).unwrap();
                let input = scratch.path().join(format!("source-{from_ext}.{from_ext}"));
                std::fs::write(&input, &source_bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let copy = scratch.path().join(format!("character-copy-{from_ext}.hwpx"));
                FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
                drive_style_dialogs(hwnd, MenuCommand::ExportParagraphStyle, StyleDialogAnswers {
                    path: None, name: Some("합성 글자 사본"), name_title: EXPORT_NAME_TITLE, popup_key: None, step: 1,
                }, 3);
                let copied = editor.open_file(copy).unwrap();
                let catalog = editor.character_style_declarations(copied).unwrap();
                assert!(catalog.iter().any(|(_, name)| name == "합성 글자 사본"));
                for (_, to_ext) in formats {
                    let bytes = std::fs::read(fixtures.join(format!("dotted-target.{to_ext}"))).unwrap();
                    let target_path = scratch.path().join(format!("target-{from_ext}-{to_ext}.{to_ext}"));
                    std::fs::write(&target_path, &bytes).unwrap();
                    state.open_document_path(hwnd, target_path.clone());
                    let baseline = editor.open_document(&bytes).unwrap();
                    let before_layout = editor.page_layout(baseline, 0..1).unwrap();
                    assert_eq!(editor.paragraph_solid_border(baseline, paragraph), Err(jueony_editor_native::DocumentError::Unsupported));
                    let before_styles = editor.paragraph_style_declarations(baseline).unwrap();
                    let declared = editor.character_style_declarations(baseline).unwrap();
                    let revision = || state.preview.borrow().page_with_version().unwrap().0.revision;
                    let before = revision();
                    let invoke = |name| drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
                        path: Some(input.to_str().unwrap().to_owned()), name, name_title: IMPORT_NAME_TITLE, popup_key: None, step: 0,
                    }, 3);
                    invoke(None);
                    assert_eq!(revision(), before);
                    invoke(Some("쪽 번호"));
                    assert_eq!(revision(), before);
                    // The source slot is captured before name confirmation; replace the file identity with equal bytes.
                    CHARACTER_FILE_REPLACEMENT.replace(Some((input.clone(), source_bytes.clone())));
                    invoke(Some("합성 글자 가져오기"));
                    assert_eq!(revision(), before);
                    invoke(Some("합성 글자 가져오기"));
                    assert_eq!(revision(), before + 1, "{from_ext}->{to_ext}: {:?}", state.preview.borrow().notice());
                    for (phase, imported) in [("edited", true), ("undo", false), ("redo", true)] {
                        if phase == "undo" { send_command(hwnd, MenuCommand::Undo); }
                        if phase == "redo" { send_command(hwnd, MenuCommand::Redo); }
                        let output = scratch.path().join(format!("{phase}-{from_ext}-{to_ext}.{to_ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let saved = editor.open_file(output).unwrap();
                        let mut styles = editor.character_style_declarations(saved).unwrap();
                        if imported { assert_eq!(styles.pop().unwrap().1, "합성 글자 가져오기"); }
                        assert_eq!(styles, declared);
                        assert_eq!(editor.paragraph_style_declarations(saved).unwrap(), before_styles);
                        assert_eq!(editor.page_layout(saved, 0..1).unwrap(), before_layout);
                    }
                    assert_eq!(std::fs::read(target_path).unwrap(), bytes);
                    assert_eq!(std::fs::read(&input).unwrap(), source_bytes);
                    println!("{from_ext} -> {to_ext}: Win32 cancel, collision, replaced source, apply, reopen, Undo and Redo");
                }
            }
        });
    }

    #[test]
    fn g038_native_style_order_roundtrips_and_undoes_once() {
        use crate::story_dialog::{STYLE_DOWN, STYLE_UP};
        crate::window::window_tabs_test::on_worker_desktop("g038_native_style_order_roundtrips_and_undoes_once", || {
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { index: 1, ..first };
            let at = TextPosition { paragraph: first, byte: 0 };
            let blank = editor.create_document().unwrap();
            let (added, user) = editor.create_paragraph_style(blank, 0, "G038 사용자").unwrap();
            let builtin = user - 1;
            let outside = builtin - 1;
            let builtin_name = editor.paragraph_style_declarations(added).unwrap().into_iter()
                .find(|(id, _)| *id == builtin).unwrap().1;
            let linked = editor.set_next_paragraph_style(added, user, builtin).unwrap();
            let linked = editor.set_next_paragraph_style(linked, builtin, user).unwrap();
            let linked = editor.set_next_paragraph_style(linked, outside, user).unwrap();
            let body = editor.paste_body(linked, at, at, "첫 문단🙂\n다른 문단").unwrap().version;
            let body = editor.set_paragraph_style(body, first, user).unwrap();
            let body = editor.set_paragraph_style(body, second, builtin).unwrap();
            let canonical = editor.encode_document(body, DocumentFormat::Hwpx).unwrap();
            let body = editor.open_document(&canonical).unwrap();

            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("source.{ext}"));
                let bytes = editor.encode_document(body, format).unwrap();
                let mut direct = jueony_editor_native::open();
                let original = direct.open_document(&bytes).unwrap();
                assert!(direct.move_paragraph_style(original, user, builtin).is_ok(), "{format:?} wrapper preflight");
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let version = || state.preview.borrow().page_with_version().unwrap().0;
                let choose = |button, rows| {
                    STYLE_ORDER_BUTTON.set(button);
                    STYLE_ORDER_ROWS_FROM_END.set(rows);
                    drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleRename, StyleDialogAnswers {
                        path: None, name: None, name_title: super::RENAME_STYLE_TITLE, popup_key: None, step: 1,
                    }, 3);
                };
                let selection = || {
                    let preview = state.preview.borrow();
                    let text = preview.text_snapshot().unwrap();
                    (text.caret, text.anchor)
                };
                let before = version();
                let selected = selection();
                choose(None, 1);
                assert_eq!(selection(), selected);
                assert_eq!(version(), before);
                STYLE_DIALOG_BEFORE_REPLY.set(Some(move_selection));
                choose(Some(STYLE_UP), 1);
                assert_eq!(version(), before);
                assert!(STYLE_ORDER_REJECTED.take());
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), before);

                let verify = |label: &str, moved: bool| {
                    let path = scratch.path().join(format!("{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let mut reader = jueony_editor_native::open();
                    let saved = reader.open_file(path).unwrap();
                    let (user, builtin) = if moved { (builtin, user) } else { (user, builtin) };
                    let declarations = reader.paragraph_style_declarations(saved).unwrap();
                    assert!(declarations.contains(&(user, "G038 사용자".into())));
                    assert!(declarations.contains(&(builtin, builtin_name.clone())));
                    assert_eq!(reader.next_paragraph_style(saved, user), Ok(Some(builtin)));
                    assert_eq!(reader.next_paragraph_style(saved, builtin), Ok(Some(user)));
                    assert_eq!(reader.next_paragraph_style(saved, outside), Ok(Some(user)));
                    assert_eq!(reader.paragraph_style(saved, first), Ok(user));
                    assert_eq!(reader.paragraph_style(saved, second), Ok(builtin));
                    assert_eq!(reader.paragraph(saved, first), Ok("첫 문단🙂"));
                    assert_eq!(reader.paragraph(saved, second), Ok("다른 문단"));
                };
                for (button, row, label) in [(STYLE_UP, 1, "up"), (STYLE_DOWN, 2, "down")] {
                    let previous = version();
                    let selected = selection();
                    choose(Some(button), row);
                    assert_eq!(selection(), selected);
                    assert!(!STYLE_ORDER_REJECTED.take(), "{format:?} {label}");
                    assert_eq!(version().revision, previous.revision + 1);
                    verify(label, true);
                    send_command(hwnd, MenuCommand::Undo);
                    verify(&format!("{label}-undo"), false);
                    let restored = version();
                    send_command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), restored);
                    send_command(hwnd, MenuCommand::Redo);
                    verify(&format!("{label}-redo"), true);
                    send_command(hwnd, MenuCommand::Undo);
                    verify(&format!("{label}-redo-undo"), false);
                }
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }
            assert_g038_caption_style_order(&window, scratch.path());
        });
    }

    #[test]
    fn g038_native_style_manager_reopens_for_consecutive_moves() {
        use crate::story_dialog::STYLE_DOWN;
        on_test_desktop("G038ConsecutiveMoves", |_| {
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { index: 1, ..first };
            let at = TextPosition { paragraph: first, byte: 0 };
            let blank = editor.create_document().unwrap();
            let (added, moving) = editor.create_paragraph_style(blank, 0, "G038 가").unwrap();
            let (added, middle) = editor.create_paragraph_style(added, 0, "G038 나").unwrap();
            let (added, last) = editor.create_paragraph_style(added, 0, "G038 다").unwrap();
            assert_eq!((middle, last), (moving + 1, moving + 2));
            // The last style continues with the moving one, so its link must follow both moves.
            let linked = editor.set_next_paragraph_style(added, last, moving).unwrap();
            let body = editor.paste_body(linked, at, at, "첫 문단🙂\n다른 문단").unwrap().version;
            let body = editor.set_paragraph_style(body, first, moving).unwrap();
            let body = editor.set_paragraph_style(body, second, last).unwrap();
            let canonical = editor.encode_document(body, DocumentFormat::Hwpx).unwrap();
            let body = editor.open_document(&canonical).unwrap();

            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("consecutive.{ext}"));
                let bytes = editor.encode_document(body, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let version = || state.preview.borrow().page_with_version().unwrap().0;
                // Where the moving, middle and last styles are after `steps` moves down.
                let verify = |label: &str, steps: u8| {
                    let (moving_id, middle_id, last_id) = match steps {
                        0 => (moving, middle, last),
                        1 => (middle, moving, last),
                        _ => (last, moving, middle),
                    };
                    let path = scratch.path().join(format!("{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let mut reader = jueony_editor_native::open();
                    let saved = reader.open_file(path).unwrap();
                    let declarations = reader.paragraph_style_declarations(saved).unwrap();
                    for expected in [(moving_id, "G038 가"), (middle_id, "G038 나"), (last_id, "G038 다")] {
                        assert!(declarations.contains(&(expected.0, expected.1.into())), "{format:?} {label}: {declarations:?}");
                    }
                    assert_eq!(reader.next_paragraph_style(saved, last_id), Ok(Some(moving_id)), "{format:?} {label}");
                    assert_eq!(reader.paragraph_style(saved, first), Ok(moving_id), "{format:?} {label}");
                    assert_eq!(reader.paragraph_style(saved, second), Ok(last_id), "{format:?} {label}");
                    assert_eq!(reader.paragraph(saved, first), Ok("첫 문단🙂"));
                    assert_eq!(reader.paragraph(saved, second), Ok("다른 문단"));
                };

                let before = version();
                STYLE_ORDER_REOPENED.take();
                STYLE_ORDER_CHAIN.with(|chain| chain.borrow_mut().push_back(STYLE_DOWN));
                STYLE_ORDER_BUTTON.set(Some(STYLE_DOWN));
                // The three user styles close the list: the moving style is the third row from its end.
                STYLE_ORDER_ROWS_FROM_END.set(3);
                drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleRename, StyleDialogAnswers {
                    path: None, name: None, name_title: super::RENAME_STYLE_TITLE, popup_key: None, step: 1,
                }, 3);
                assert!(!STYLE_ORDER_REJECTED.take(), "{format:?}");
                assert!(STYLE_ORDER_CHAIN.with(|chain| chain.borrow().is_empty()), "{format:?}: the reopened manager was not shown");
                let reopened = STYLE_ORDER_REOPENED.take();
                // The manager reopened on the moved style after each move; the last one was only closed.
                assert_eq!(reopened.len(), 2, "{format:?}: {reopened:?}");
                assert!(reopened[0].starts_with(&format!("G038 가 (#{middle})")), "{format:?}: {reopened:?}");
                assert!(reopened[1].starts_with(&format!("G038 가 (#{last})")), "{format:?}: {reopened:?}");
                assert_eq!(version().revision, before.revision + 2, "{format:?}: every move is its own edit");
                verify("moved-twice", 2);
                send_command(hwnd, MenuCommand::Undo);
                verify("undo-once", 1);
                send_command(hwnd, MenuCommand::Undo);
                verify("undo-twice", 0);
                let restored = version();
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), restored, "{format:?}: two moves leave exactly two Undo steps");
                send_command(hwnd, MenuCommand::Redo);
                send_command(hwnd, MenuCommand::Redo);
                verify("redo-twice", 2);
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                println!("G038 {ext}: manager reopened on the moved style for two consecutive moves");
            }
        });
    }

    /// The G038 all-owner input: the object-stories fixture (a body table with
    /// a caption and a rectangle text box) with two adjacent paragraph styles
    /// that every paragraph outside a locked object references in turn, in
    /// document order. The HWP input is the same document saved by the editor.
    fn g038_owner_order_fixture(format: DocumentFormat) -> Vec<u8> {
        use std::io::{Cursor, Read};
        const SOURCE: &[u8] = include_bytes!("../tests/fixtures/object-stories.hwpx");
        let mut header = String::new();
        zip::ZipArchive::new(Cursor::new(SOURCE)).unwrap()
            .by_name("Contents/header.xml").unwrap().read_to_string(&mut header).unwrap();
        let count = {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let styles = xml.descendants().find(|node| node.has_tag_name("styles")).unwrap();
            styles.children().filter(|node| node.has_tag_name("style")).count()
        };
        let first = u8::try_from(count).unwrap();
        let second = first + 1;
        let with_styles = rewrite_style_header(SOURCE, |mut header| {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let styles = xml.descendants().find(|node| node.has_tag_name("styles")).unwrap();
            let base = styles.children().find(|node| node.has_tag_name("style") && node.attribute("id") == Some("0")).unwrap();
            let (para, character, language) = (
                base.attribute("paraPrIDRef").unwrap(), base.attribute("charPrIDRef").unwrap(), base.attribute("langID").unwrap(),
            );
            let added: String = [(first, "G038 소유 앞", second), (second, "G038 소유 뒤", first)].iter()
                .map(|(id, name, next)| format!(concat!(
                    r#"<hh:style id="{id}" type="PARA" name="{name}" engName="" paraPrIDRef="{para}" "#,
                    r#"charPrIDRef="{character}" nextStyleIDRef="{next}" langID="{language}" lockForm="0"/>"#,
                ), id = id, name = name, para = para, character = character, next = next, language = language))
                .collect();
            let end = styles.children().filter(|node| node.has_tag_name("style")).last().unwrap().range().end;
            let item_count = styles.attribute_node("itemCnt").unwrap().range_value();
            header.insert_str(end, &added);
            header.replace_range(item_count, &(count + 2).to_string());
            header
        });
        let rewritten = rewrite_style_xml(&with_styles, "Contents/section0.xml", |mut section| {
            let xml = roxmltree::Document::parse(&section).unwrap();
            let references: Vec<_> = xml.descendants()
                .filter(|node| node.has_tag_name("p"))
                .filter(|node| !node.ancestors().any(|owner| owner.attribute("lock") == Some("1")))
                .filter_map(|node| node.attribute_node("styleIDRef").map(|attribute| attribute.range_value()))
                .collect();
            assert!(references.len() > 2, "object-stories has nested paragraph lists");
            for (index, range) in references.into_iter().enumerate().rev() {
                section.replace_range(range, &(if index % 2 == 0 { first } else { second }).to_string());
            }
            section
        });
        let mut editor = jueony_editor_native::open();
        let version = editor.open_document(&rewritten).unwrap();
        editor.encode_document(version, format).unwrap()
    }

    #[test]
    fn g038_native_all_owner_style_order_in_both_formats() {
        use crate::{file_dialog::modal_test::FORM_SAVE_REQUEST, story_dialog::STYLE_DOWN};
        on_test_desktop("G038AllOwners", |_| {
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            // Body paragraph 0 hosts the rectangle text box and paragraph 1 the table, so the
            // paragraph style read refuses both as not plain. The empty paragraph after the table
            // is plain; as the seventh paragraph list in document order it references `first`.
            let body = Paragraph { section: 0, index: 2 };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                // A body table with a caption and a rectangle text box; every paragraph
                // list references the two last paragraph styles in turn.
                let bytes = g038_owner_order_fixture(format);
                let input = scratch.path().join(format!("owner-order.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let version = || state.preview.borrow().page_with_version().unwrap().0;
                let styles = state.preview.borrow().stored_body_styles().unwrap().1;
                let id = |name: &str| styles.iter().find(|(_, label)| label == name).unwrap().0;
                let (first, second) = (id("G038 소유 앞"), id("G038 소유 뒤"));
                assert_eq!(second, first + 1, "{format:?}");
                let reference = |label: &str, moved: bool| {
                    let path = scratch.path().join(format!("{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let mut reader = jueony_editor_native::open();
                    let saved = reader.open_file(path).unwrap();
                    let (front, back) = if moved { (second, first) } else { (first, second) };
                    let declarations = reader.paragraph_style_declarations(saved).unwrap();
                    assert!(declarations.contains(&(front, "G038 소유 앞".into())), "{format:?} {label}: {declarations:?}");
                    assert!(declarations.contains(&(back, "G038 소유 뒤".into())), "{format:?} {label}: {declarations:?}");
                    assert_eq!(reader.next_paragraph_style(saved, front), Ok(Some(back)), "{format:?} {label}");
                    assert_eq!(reader.paragraph(saved, body), Ok(""), "{format:?} {label}");
                    assert_eq!(reader.paragraph_style(saved, body), Ok(front), "{format:?} {label}");
                };
                reference("opened", false);
                state.open_document_path(hwnd, input.clone());
                let before = version();
                let unchanged = state.preview.borrow().serialize_for_page_approval_test(format);

                STYLE_ORDER_REOPENED.take();
                STYLE_ORDER_BUTTON.set(Some(STYLE_DOWN));
                // The two fixture styles close the paragraph style list.
                STYLE_ORDER_ROWS_FROM_END.set(2);
                drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleRename, StyleDialogAnswers {
                    path: None, name: None, name_title: super::RENAME_STYLE_TITLE, popup_key: None, step: 1,
                }, 3);
                assert!(!STYLE_ORDER_REJECTED.take(), "{format:?}: {:?}", state.preview.borrow().notice());
                assert_eq!(version().revision, before.revision + 1, "{format:?}: {:?}", state.preview.borrow().notice());
                assert_eq!(STYLE_ORDER_REOPENED.take().len(), 1, "{format:?}: the manager reopens once and is closed");
                let moved = state.preview.borrow().serialize_for_page_approval_test(format);
                assert_ne!(moved, unchanged);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), unchanged, "{format:?} Undo");
                send_command(hwnd, MenuCommand::Redo);
                assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), moved, "{format:?} Redo");

                let copy = scratch.path().join(format!("saved-as.{ext}"));
                FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
                send_command(hwnd, MenuCommand::SaveAs);
                assert!(FORM_SAVE_REQUEST.take().is_none());
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(copy).unwrap();
                assert_eq!(reader.paragraph_style(saved, body), Ok(second), "{format:?} SaveAs");
                assert!(reader.paragraph_style_declarations(saved).unwrap().contains(&(second, "G038 소유 앞".into())));
                reference("moved", true);
                assert_eq!(std::fs::read(&input).unwrap(), bytes, "{format:?}: the opened file is not rewritten");
                println!("G038 {ext}: caption, text box and body references moved with one Undo and SaveAs");
            }
        });
    }

    fn assert_g038_caption_style_order(window: &Window, scratch: &Path) {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
        use crate::story_dialog::{STYLE_DOWN, STYLE_UP};
        use jueony_editor_native::{BodyObjectAddress, BodyObjectStory, CellParagraph, CellTextRange, ReplaceCellText};
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, SetActiveWindow, SetFocus};

        let mut editor = jueony_editor_native::open();
        let host = Paragraph { section: 0, index: 0 };
        let after_table = Paragraph { index: 1, ..host };
        let neighbor = Paragraph { index: 2, ..host };
        let at = TextPosition { paragraph: host, byte: 0 };
        let blank = editor.create_document().unwrap();
        let (version, caption_style) = editor.create_paragraph_style(blank, 0, "G038 위쪽 캡션").unwrap();
        let (version, neighboring_style) = editor.create_paragraph_style(version, 0, "G038 표 이웃").unwrap();
        let version = editor.set_next_paragraph_style(version, caption_style, neighboring_style).unwrap();
        let version = editor.set_next_paragraph_style(version, neighboring_style, caption_style).unwrap();
        let version = editor.paste_body(version, at, at, "\n독립 본문").unwrap().version;
        let version = editor.set_paragraph_style(version, after_table, neighboring_style).unwrap();
        // Leave room inside the body clip for either lateral caption and the complete table.
        let version = editor.insert_table_with_width(version, at, 1, 2, jueony_editor_native::PageLength(28_000)).unwrap().version;
        // Table creation adds an empty body paragraph immediately after the table.
        assert_eq!(editor.paragraph(version, after_table), Ok(""));
        assert_eq!(editor.paragraph_style(version, after_table), Ok(0));
        assert_eq!(editor.paragraph(version, neighbor), Ok("독립 본문"));
        assert_eq!(editor.paragraph_style(version, neighbor), Ok(neighboring_style));
        let tables = editor.tables(version, host).unwrap();
        let [table] = tables.as_slice() else { panic!("expected one direct fixture table") };
        let table = *table;
        let mut version = version;
        for (column, text) in [(0, "왼쪽 셀"), (1, "오른쪽 셀")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange {
                    paragraph: CellParagraph { table, row: 0, column, paragraph: 0 }, bytes: 0..0,
                }, replacement: text,
            }).unwrap().version;
        }
        let basic = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let fixture = |side, multiple: bool| rewrite_style_xml(&basic, "Contents/section0.xml", |mut xml| {
            let parsed = roxmltree::Document::parse(&xml).unwrap();
            let mut tables = parsed.descendants().filter(|node| node.has_tag_name("tbl"));
            let table = tables.next().expect("one direct fixture table");
            assert!(tables.next().is_none());
            let before_margin = table.children().find(|node| node.has_tag_name("inMargin")).unwrap().range().start;
            let paragraphs: Vec<_> = table.descendants().filter(|node| node.has_tag_name("p")).collect();
            let [left, right] = paragraphs.as_slice() else { panic!("expected two fixture cell paragraphs") };
            let right = right.attribute_node("styleIDRef").unwrap().range_value();
            let left = left.attribute_node("styleIDRef").unwrap().range_value();
            xml.replace_range(right, &caption_style.to_string());
            xml.replace_range(left, &neighboring_style.to_string());
            let line_size = if matches!(side, "LEFT" | "RIGHT") { 7000 } else { 42520 };
            let caption_paragraph = |id| format!(concat!(
                r#"<hp:p id="{id}" paraPrIDRef="0" styleIDRef="{style}" pageBreak="0" columnBreak="0" merged="0">"#,
                r#"<hp:run charPrIDRef="0"><hp:t>Caption1</hp:t></hp:run>"#,
                r#"<hp:linesegarray><hp:lineseg textpos="0" vertpos="0" vertsize="1000" textheight="1000" "#,
                r#"baseline="850" spacing="600" horzpos="0" horzsize="{line_size}" flags="393216"/></hp:linesegarray></hp:p>"#,
            ), id = id, style = caption_style, line_size = line_size);
            let first = caption_paragraph(2001);
            let second = if multiple { caption_paragraph(2002) } else { String::new() };
            xml.insert_str(before_margin, &format!(concat!(
                r#"<hp:caption side="{side}" fullSz="0" width="{width}" gap="850" lastWidth="{line_size}">"#,
                r#"<hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" "#,
                r#"linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0">"#,
                "{first}{second}</hp:subList></hp:caption>",
            ), side = side, width = if matches!(side, "LEFT" | "RIGHT") { 7000 } else { 8504 },
                line_size = line_size, first = first, second = second));
            xml
        });
        let top = editor.open_document(&fixture("TOP", false)).unwrap();
        let bottom = editor.open_document(&fixture("BOTTOM", false)).unwrap();
        let left = editor.open_document(&fixture("LEFT", false)).unwrap();
        let right = editor.open_document(&fixture("RIGHT", false)).unwrap();
        let multiline = editor.open_document(&fixture("LEFT", true)).unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let choose = |button, rows| {
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
                assert_eq!(GetActiveWindow(), hwnd, "caption style popup owner");
            }
            STYLE_ORDER_BUTTON.set(Some(button));
            STYLE_ORDER_ROWS_FROM_END.set(rows);
            drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleRename, StyleDialogAnswers {
                path: None, name: None, name_title: super::RENAME_STYLE_TITLE, popup_key: None, step: 1,
            }, 3);
        };
        let current = || state.preview.borrow().page_with_version().unwrap().0;
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            for (direction, caption_document) in [("TOP", top), ("BOTTOM", bottom), ("LEFT", left), ("RIGHT", right)] {
                let bytes = editor.encode_document(caption_document, format).unwrap();
                let before = editor.open_document(&bytes).unwrap();
                let layout = editor.page_layout(before, 0..1).unwrap();
                let owner = BodyObjectAddress { anchor: table.anchor, control: table.control };
                assert_eq!(layout.total_pages, 1);
                assert_eq!(layout.pages[0].table_cells.len(), 2);
                assert_eq!(editor.paragraph(before, after_table), Ok(""), "{format:?} input");
                assert_eq!(editor.paragraph_style(before, after_table), Ok(0), "{format:?} input");
                assert_eq!(editor.paragraph(before, neighbor), Ok("독립 본문"), "{format:?} input");
                assert_eq!(editor.paragraph_style(before, neighbor), Ok(neighboring_style), "{format:?} input");
                assert_eq!(editor.body_object_owners(before, host, BodyObjectStory::Caption).unwrap(), [owner]);
                assert_eq!(editor.body_object_text(before, owner, BodyObjectStory::Caption, 0), Ok("Caption1"));
                let proof = g038_caption_reference(&bytes, direction);
                assert_eq!(proof.0, caption_style);
                if matches!(direction, "LEFT" | "RIGHT") {
                    let page = &layout.pages[0];
                    let ink = page.text.iter().find(|run| run.text == "Caption1").unwrap().bounds;
                    let left = page.table_cells[0].bounds;
                    let right = page.table_cells[1].bounds;
                    assert!(if direction == "LEFT" { ink.x + ink.width <= left.x + 0.02 }
                        else { ink.x >= right.x + right.width - 0.02 }, "{ext} {direction}: {ink:?}");
                }


                let input = scratch.join(format!("g038-{direction}-caption.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let verify = |bytes: &[u8], moved: bool| {
                    let (caption, neighbor_id) = if moved { (neighboring_style, caption_style) } else { (caption_style, neighboring_style) };
                    let mut reader = jueony_editor_native::open();
                    let version = reader.open_document(bytes).unwrap();
                    let declarations = reader.paragraph_style_declarations(version).unwrap();
                    assert!(declarations.contains(&(caption, "G038 위쪽 캡션".into())));
                    assert!(declarations.contains(&(neighbor_id, "G038 표 이웃".into())));
                    assert_eq!(reader.next_paragraph_style(version, caption), Ok(Some(neighbor_id)));
                    assert_eq!(reader.next_paragraph_style(version, neighbor_id), Ok(Some(caption)));
                    assert_eq!(reader.paragraph(version, after_table), Ok(""));
                    assert_eq!(reader.paragraph_style(version, after_table), Ok(0));
                    assert_eq!(reader.paragraph_style(version, neighbor), Ok(neighbor_id));
                    assert_eq!(reader.paragraph(version, neighbor), Ok("독립 본문"));
                    assert_eq!(reader.body_object_owners(version, host, BodyObjectStory::Caption).unwrap(), [owner]);
                    assert_eq!(reader.body_object_text(version, owner, BodyObjectStory::Caption, 0), Ok("Caption1"));
                    assert_eq!(reader.page_layout(version, 0..1).unwrap(), layout);
                    assert_eq!(g038_grid_cell_references(bytes, false, None), [(0, 0, neighbor_id), (0, 1, caption)]);
                    assert_eq!(g038_caption_reference(bytes, direction), (caption, proof.1, proof.2));
                };
                let readback = |moved| verify(&state.preview.borrow().serialize_for_page_approval_test(format), moved);
                let previous = current();
                eprintln!("G038 {format:?} {direction} caption style order");
                choose(STYLE_UP, 1);
                assert!(!STYLE_ORDER_REJECTED.take(), "{format:?} direct {direction} caption");
                assert_eq!(current().revision, previous.revision + 1);
                readback(true);
                send_command(hwnd, MenuCommand::Undo);
                readback(false);
                let undone = current();
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(current(), undone);
                send_command(hwnd, MenuCommand::Redo);
                assert_eq!(current().revision, undone.revision + 1);
                readback(true);

                let output = scratch.join(format!("g038-{direction}-caption-saved.{ext}"));
                FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
                send_command(hwnd, MenuCommand::SaveAs);
                assert!(FORM_SAVE_REQUEST.take().is_none());
                verify(&std::fs::read(output).unwrap(), true);
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }

            // A caption with two paragraphs is not a direct caption story, so the all-owner path
            // moves it, as it moves the two-paragraph object-stories caption in the wrapper. This
            // new document's template track-change record kept it out until `6d9ae1965`; now both
            // caption paragraphs, the cells and the body neighbour move as one edit with one Undo.
            let multiple = scratch.join(format!("g038-multiple-paragraph-caption.{ext}"));
            let multiline_bytes = editor.encode_document(multiline, format).unwrap();
            let reopened = editor.open_document(&multiline_bytes).unwrap();
            let multiline_layout = editor.page_layout(reopened, 0..1).unwrap();
            let check = |bytes: &[u8], moved: bool| {
                let (caption, neighbor_id) = if moved { (neighboring_style, caption_style) } else { (caption_style, neighboring_style) };
                let mut reader = jueony_editor_native::open();
                let version = reader.open_document(bytes).unwrap();
                let declarations = reader.paragraph_style_declarations(version).unwrap();
                assert!(declarations.contains(&(caption, "G038 위쪽 캡션".into())), "{format:?} multiple: {declarations:?}");
                assert!(declarations.contains(&(neighbor_id, "G038 표 이웃".into())), "{format:?} multiple: {declarations:?}");
                assert_eq!(reader.next_paragraph_style(version, caption), Ok(Some(neighbor_id)), "{format:?} multiple");
                assert_eq!(reader.next_paragraph_style(version, neighbor_id), Ok(Some(caption)), "{format:?} multiple");
                assert_eq!(reader.paragraph_style(version, after_table), Ok(0), "{format:?} multiple");
                assert_eq!(reader.paragraph_style(version, neighbor), Ok(neighbor_id), "{format:?} multiple");
                assert_eq!(reader.paragraph(version, neighbor), Ok("독립 본문"), "{format:?} multiple");
                assert_eq!(reader.page_layout(version, 0..1).unwrap(), multiline_layout, "{format:?} multiple");
                assert_eq!(g038_grid_cell_references(bytes, false, None), [(0, 0, neighbor_id), (0, 1, caption)]);
                assert_eq!(g038_caption_styles(bytes), [caption, caption], "{format:?}: both caption paragraphs");
            };
            check(&multiline_bytes, false);
            std::fs::write(&multiple, &multiline_bytes).unwrap();
            state.open_document_path(hwnd, multiple.clone());
            let unchanged = current();
            let opened = state.preview.borrow().serialize_for_page_approval_test(format);
            choose(STYLE_DOWN, 2);
            assert!(!STYLE_ORDER_REJECTED.take(), "{format:?} multiple-paragraph caption: {:?}", state.preview.borrow().notice());
            assert_eq!(current().revision, unchanged.revision + 1, "{format:?} multiple-paragraph caption");
            let moved = state.preview.borrow().serialize_for_page_approval_test(format);
            check(&moved, true);
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), opened, "{format:?} multiple Undo");
            let undone = current();
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(current(), undone, "{format:?}: the move is one Undo step");
            send_command(hwnd, MenuCommand::Redo);
            assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), moved, "{format:?} multiple Redo");
            let output = scratch.join(format!("g038-multiple-paragraph-caption-saved.{ext}"));
            FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            check(&std::fs::read(output).unwrap(), true);
            assert_eq!(std::fs::read(multiple).unwrap(), multiline_bytes);
        }
    }

    /// The style references of every paragraph of the one saved caption, in order.
    fn g038_caption_styles(bytes: &[u8]) -> Vec<u8> {
        use std::io::Read;

        let document = rhwp_wrap::open_document(bytes).unwrap();
        let inspection = document.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(inspection)).unwrap();
        let mut section = String::new();
        zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
        let tree = roxmltree::Document::parse(&section).unwrap();
        let mut captions = tree.descendants().filter(|node| node.has_tag_name("caption"));
        let caption = captions.next().expect("one saved caption");
        assert!(captions.next().is_none());
        let list = caption.children().find(|node| node.has_tag_name("subList")).unwrap();
        list.children().filter(|node| node.has_tag_name("p"))
            .map(|paragraph| paragraph.attribute("styleIDRef").unwrap().parse().unwrap())
            .collect()
    }

    fn g038_caption_reference(bytes: &[u8], direction: &str) -> (u8, u16, u16) {
        use std::io::Read;

        let document = rhwp_wrap::open_document(bytes).unwrap();
        let inspection = document.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(inspection)).unwrap();
        let mut section = String::new();
        zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
        let tree = roxmltree::Document::parse(&section).unwrap();
        let mut captions = tree.descendants().filter(|node| node.has_tag_name("caption"));
        let caption = captions.next().expect("one saved caption");
        assert!(captions.next().is_none());
        assert_eq!(caption.attribute("side"), Some(direction));
        assert!(caption.parent().unwrap().has_tag_name("tbl"));
        let paragraph = g038_story_paragraph(&tree, "caption");
        let mut runs = paragraph.children().filter(|node| node.has_tag_name("run"));
        let run = runs.next().expect("one stored caption run");
        assert!(runs.next().is_none());
        (
            paragraph.attribute("styleIDRef").unwrap().parse().unwrap(),
            paragraph.attribute("paraPrIDRef").unwrap().parse().unwrap(),
            run.attribute("charPrIDRef").unwrap().parse().unwrap(),
        )
    }


    #[test]
    #[ignore = "requires a separate isolated Win32 process"]
    fn g038_native_direct_header_style_order_hwp() {
        on_test_desktop("G038HeaderOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::HeaderFooterPair));
    }

    #[test]
    #[ignore = "requires a separate isolated Win32 process"]
    fn g038_native_direct_header_style_order_hwpx() {
        on_test_desktop("G038HeaderOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::HeaderFooterPair));
    }

    #[test]
    #[ignore = "requires generated G038 footnote fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_footnote_style_order_hwp() {
        on_test_desktop("G038FootnoteOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::Footnote));
    }

    #[test]
    #[ignore = "requires generated G038 footnote fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_footnote_style_order_hwpx() {
        on_test_desktop("G038FootnoteOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::Footnote));
    }

    #[test]
    #[ignore = "requires generated G038 footer fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_footer_style_order_hwp() {
        on_test_desktop("G038FooterOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::Footer));
    }

    #[test]
    #[ignore = "requires generated G038 footer fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_footer_style_order_hwpx() {
        on_test_desktop("G038FooterOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::Footer));
    }

    #[test]
    #[ignore = "requires generated G038 endnote fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_endnote_style_order_hwp() {
        on_test_desktop("G038EndnoteOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::Endnote));
    }

    #[test]
    #[ignore = "requires generated G038 endnote fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_endnote_style_order_hwpx() {
        on_test_desktop("G038EndnoteOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::Endnote));
    }

    #[test]
    #[ignore = "requires generated G038 flat cell fixtures and a separate isolated Win32 process"]
    fn g038_native_flat_cell_style_order_hwp() {
        on_test_desktop("G038FlatCellOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::FlatCell));
    }

    #[test]
    #[ignore = "requires generated G038 flat cell fixtures and a separate isolated Win32 process"]
    fn g038_native_flat_cell_style_order_hwpx() {
        on_test_desktop("G038FlatCellOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::FlatCell));
    }

    #[test]
    #[ignore = "requires generated G038 1×2 fixtures and a separate isolated Win32 process"]
    fn g038_native_flat_grid_style_order_hwp() {
        on_test_desktop("G038FlatGridOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::FlatGrid));
    }

    #[test]
    #[ignore = "requires generated G038 1×2 fixtures and a separate isolated Win32 process"]
    fn g038_native_flat_grid_style_order_hwpx() {
        on_test_desktop("G038FlatGridOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::FlatGrid));
    }

    #[test]
    #[ignore = "requires generated G038 depth-one fixtures and a separate isolated Win32 process"]
    fn g038_native_nested_leaf_style_order_hwp() {
        on_test_desktop("G038NestedLeafOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::NestedLeaf));
    }

    #[test]
    #[ignore = "requires generated G038 depth-one fixtures and a separate isolated Win32 process"]
    fn g038_native_nested_leaf_style_order_hwpx() {
        on_test_desktop("G038NestedLeafOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::NestedLeaf));
    }

    #[test]
    #[ignore = "requires generated G038 two-leaf fixtures and a separate isolated Win32 process"]
    fn g038_native_two_nested_leaves_style_order_hwp() {
        on_test_desktop("G038TwoNestedLeavesHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::NestedPair));
    }

    #[test]
    #[ignore = "requires generated G038 two-leaf fixtures and a separate isolated Win32 process"]
    fn g038_native_two_nested_leaves_style_order_hwpx() {
        on_test_desktop("G038TwoNestedLeavesHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::NestedPair));
    }

    #[test]
    #[ignore = "requires generated G038 mixed-cell fixtures and a separate isolated Win32 process"]
    fn g038_native_mixed_direct_and_nested_style_order_hwp() {
        on_test_desktop("G038MixedCellOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::MixedCells));
    }

    #[test]
    #[ignore = "requires generated G038 Rectangle fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_rectangle_style_order_hwp() {
        on_test_desktop("G038RectangleOrderHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::Rectangle));
    }

    #[test]
    #[ignore = "requires generated G038 Rectangle fixtures and a separate isolated Win32 process"]
    fn g038_native_direct_rectangle_style_order_hwpx() {
        on_test_desktop("G038RectangleOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::Rectangle));
    }

    fn g038_rectangle_paragraph_reference(bytes: &[u8], source: &str) -> (u8, Vec<u32>) {
        use std::io::Read;
        let document = rhwp_wrap::open_document(bytes).unwrap();
        let inspection = document.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(inspection)).unwrap();
        let mut section = String::new();
        zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
        let xml = roxmltree::Document::parse(&section).unwrap();
        let mut rectangles = xml.descendants().filter(|node| node.tag_name().name() == "rect");
        let rectangle = rectangles.next().expect("one direct Rectangle");
        assert!(rectangles.next().is_none());
        let host = rectangle.parent().unwrap().parent().unwrap();
        assert_eq!(host.tag_name().name(), "p");
        assert_eq!(host.parent(), Some(xml.root_element()));
        let draw = rectangle.children().find(|node| node.tag_name().name() == "drawText").unwrap();
        let list = draw.children().find(|node| node.tag_name().name() == "subList").unwrap();
        let mut paragraphs = list.children().filter(|node| node.tag_name().name() == "p");
        let leaf = paragraphs.next().expect("one Rectangle text paragraph");
        assert!(paragraphs.next().is_none());
        let text: String = leaf.descendants().filter(|node| node.tag_name().name() == "t")
            .filter_map(|node| node.text()).collect();
        assert_eq!(text, source);
        let styles: Vec<_> = leaf.children().filter(|node| node.tag_name().name() == "run")
            .map(|run| run.attribute("charPrIDRef").unwrap().parse().unwrap()).collect();
        assert!(!styles.is_empty());
        (leaf.attribute("styleIDRef").unwrap().parse().unwrap(), styles)
    }

    #[test]
    #[ignore = "requires generated G038 mixed-cell fixtures and a separate isolated Win32 process"]
    fn g038_native_mixed_direct_and_nested_style_order_hwpx() {
        on_test_desktop("G038MixedCellOrderHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::MixedCells));
    }

    #[test]
    #[ignore = "requires generated shared-style G038 fixtures and a separate isolated Win32 process"]
    fn g038_native_shared_nested_leaf_style_order_hwp() {
        on_test_desktop("G038SharedNestedStyleHwp", |desktop| exercise_g038_story_order(desktop, "hwp", DocumentFormat::Hwp, G038Story::SharedNested));
    }

    #[test]
    #[ignore = "requires generated shared-style G038 fixtures and a separate isolated Win32 process"]
    fn g038_native_shared_nested_leaf_style_order_hwpx() {
        on_test_desktop("G038SharedNestedStyleHwpx", |desktop| exercise_g038_story_order(desktop, "hwpx", DocumentFormat::Hwpx, G038Story::SharedNested));
    }

    #[derive(Clone, Copy)]
    enum G038Story { HeaderFooterPair, Footer, Footnote, Endnote, FlatCell, FlatGrid, NestedLeaf, NestedPair, SharedNested, MixedCells, Rectangle }

    fn g038_story_paragraph<'a, 'input>(
        xml: &'a roxmltree::Document<'input>, tag: &str,
    ) -> roxmltree::Node<'a, 'input> {
        let mut stories = xml.descendants().filter(|node| node.has_tag_name(tag));
        let story = stories.next().expect("direct header or footer");
        assert!(stories.next().is_none());
        let list = story.children().find(|node| node.has_tag_name("subList")).unwrap();
        let mut paragraphs = list.children().filter(|node| node.has_tag_name("p"));
        let paragraph = paragraphs.next().expect("one story paragraph");
        assert!(paragraphs.next().is_none());
        paragraph
    }

    fn g038_paired_story_fixture(format: DocumentFormat, footer_is_odd: bool) -> Vec<u8> {
        use rhwp_wrap::{HeaderFooterKind, HeaderFooterPages};

        let mut editor = jueony_editor_native::open();
        let first = Paragraph { section: 0, index: 0 };
        let second = Paragraph { index: 1, ..first };
        let start = TextPosition { paragraph: first, byte: 0 };
        let blank = editor.create_document().unwrap();
        let (version, header_style) = editor.create_paragraph_style(blank, 0, "G039 직속 홀수").unwrap();
        let (version, body_style) = editor.create_paragraph_style(version, header_style, "G038 본문 이웃").unwrap();
        let version = editor.set_next_paragraph_style(version, header_style, body_style).unwrap();
        let version = editor.set_next_paragraph_style(version, body_style, header_style).unwrap();
        let version = editor.paste_body(version, start, start, "본문\n독립 본문").unwrap().version;
        let version = editor.set_paragraph_style(version, first, body_style).unwrap();
        let version = editor.set_paragraph_style(version, second, body_style).unwrap();
        let hwpx = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();

        let mut stories = rhwp_wrap::open_document(&hwpx).unwrap();
        for (kind, text) in [
            (HeaderFooterKind::Header, "합성 머리말"),
            (HeaderFooterKind::Footer, "합성 꼬리말"),
        ] {
            let address = stories.create_header_footer(0, kind, HeaderFooterPages::Odd).unwrap();
            stories.replace_header_footer_text(address, 0..0, text).unwrap();
            stories.bold_header_footer(address).unwrap();
        }
        let hwpx = stories.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let canonical = rewrite_style_xml(&hwpx, "Contents/section0.xml", |mut section| {
            let xml = roxmltree::Document::parse(&section).unwrap();
            let mut edits = Vec::new();
            for (tag, style) in [("header", header_style), ("footer", body_style)] {
                let paragraph = g038_story_paragraph(&xml, tag);
                edits.push((paragraph.attribute_node("styleIDRef").unwrap().range_value(), style.to_string()));
                if tag == "footer" && !footer_is_odd {
                    let story = paragraph.parent().unwrap().parent().unwrap();
                    let parity = story.attribute_node("applyPageType").unwrap().range_value();
                    assert_eq!(&section[parity.clone()], "ODD");
                    edits.push((parity, "EVEN".to_owned()));
                }
                // The plain synthetic stories need one persisted line in both serializers.
                let lines = paragraph.children().find(|node| node.has_tag_name("linesegarray"))
                    .map(|node| node.range()).unwrap_or_else(|| {
                        let before_close = paragraph.range().end - "</hp:p>".len();
                        assert!(section[before_close..paragraph.range().end].eq("</hp:p>"));
                        before_close..before_close
                    });
                edits.push((lines, concat!(
                    r#"<hp:linesegarray><hp:lineseg textpos="0" vertpos="0" vertsize="1000" "#,
                    r#"textheight="1000" baseline="850" spacing="600" horzpos="0" horzsize="42520" "#,
                    r#"flags="393216"/></hp:linesegarray>"#,
                ).to_owned()));
            }
            edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
            for (range, replacement) in edits {
                section.replace_range(range, &replacement);
            }
            section
        });
        let fixture = editor.open_document(&canonical).unwrap();
        editor.encode_document(fixture, format).unwrap()
    }

    fn g038_paired_story_references(bytes: &[u8]) -> [u8; 2] {
        use std::io::Read;
        let document = rhwp_wrap::open_document(bytes).unwrap();
        let inspection = document.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(inspection)).unwrap();
        let mut section = String::new();
        zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
        let xml = roxmltree::Document::parse(&section).unwrap();
        ["header", "footer"].map(|tag| {
            g038_story_paragraph(&xml, tag).attribute("styleIDRef").unwrap().parse().unwrap()
        })
    }

    fn g038_grid_cell_references(bytes: &[u8], nested: bool, direct_sibling_style: Option<u8>) -> Vec<(u16, u16, u8)> {
        use std::io::Read;
        let document = rhwp_wrap::open_document(bytes).unwrap();
        let inspection = document.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(inspection)).unwrap();
        let mut section = String::new();
        zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut section).unwrap();
        let xml = roxmltree::Document::parse(&section).unwrap();
        let tables: Vec<_> = xml.descendants().filter(|node| node.is_element() && node.tag_name().name() == "tbl").collect();
        let table = match tables.as_slice() {
            [table] if !nested => table,
            [outer, inner] if nested => {
                let host = inner.ancestors().skip(1).find(|node| node.tag_name().name() == "tc").unwrap();
                let address = host.children().find(|node| node.tag_name().name() == "cellAddr").unwrap();
                assert_eq!(address.attribute("rowAddr"), Some("0"));
                assert_eq!(address.attribute("colAddr"), Some("0"));
                assert!(host.ancestors().any(|node| node == *outer));
                if let Some(style) = direct_sibling_style {
                    let mut siblings = host.parent().unwrap().children()
                        .filter(|node| node.tag_name().name() == "tc" && *node != host);
                    let sibling = siblings.next().expect("direct sibling cell");
                    assert!(siblings.next().is_none());
                    let address = sibling.children().find(|node| node.tag_name().name() == "cellAddr").unwrap();
                    assert_eq!(address.attribute("rowAddr"), Some("0"));
                    assert_eq!(address.attribute("colAddr"), Some("1"));
                    let list = sibling.children().find(|node| node.tag_name().name() == "subList").unwrap();
                    let mut paragraphs = list.children().filter(|node| node.tag_name().name() == "p");
                    let paragraph = paragraphs.next().expect("plain direct sibling paragraph");
                    assert!(paragraphs.next().is_none());
                    assert_eq!(paragraph.attribute("styleIDRef").unwrap().parse::<u8>().unwrap(), style);
                    assert_eq!(paragraph.descendants().find(|node| node.tag_name().name() == "t").and_then(|node| node.text()), Some("이웃셀"));
                }
                inner
            }
            _ => panic!("unexpected G038 table structure"),
        };
        let mut references = Vec::new();
        for cell in table.children().filter(|node| node.is_element() && node.tag_name().name() == "tr")
            .flat_map(|row| row.children().filter(|node| node.is_element() && node.tag_name().name() == "tc"))
        {
            let child = |name| cell.children().find(|node| node.is_element() && node.tag_name().name() == name).unwrap();
            let address = child("cellAddr");
            let row = address.attribute("rowAddr").unwrap().parse().unwrap();
            let column = address.attribute("colAddr").unwrap().parse().unwrap();
            let paragraphs: Vec<_> = child("subList").children()
                .filter(|node| node.is_element() && node.tag_name().name() == "p").collect();
            let [paragraph] = paragraphs.as_slice() else { panic!("expected one direct cell paragraph") };
            references.push((row, column, paragraph.attribute("styleIDRef").unwrap().parse().unwrap()));
        }
        references
    }

    fn exercise_g038_story_order(desktop: usize, ext: &str, format: DocumentFormat, story: G038Story) {
        use crate::{file_dialog::modal_test::FORM_SAVE_REQUEST, profile_directory::MACRO_TEST_PROFILE, story_dialog::{STYLE_DOWN, STYLE_UP}};
        use jueony_editor_native::HeaderFooterKind;
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
        let flat_grid = matches!(story, G038Story::FlatGrid);
        let mixed_cells = matches!(story, G038Story::MixedCells);
        let shared_nested = matches!(story, G038Story::SharedNested);
        let nested_pair = matches!(story, G038Story::NestedPair) || mixed_cells || shared_nested;
        let nested_leaf = matches!(story, G038Story::NestedLeaf) || nested_pair;
        let rectangle = matches!(story, G038Story::Rectangle);
        let paired_stories = matches!(story, G038Story::HeaderFooterPair);
        let fixture_env = match story {
            G038Story::FlatGrid => "JUEONY_G038_GRID_FIXTURES",
            G038Story::NestedLeaf => "JUEONY_G038_NESTED_FIXTURES",
            G038Story::NestedPair => "JUEONY_G038_TWO_NESTED_LEAVES_FIXTURES",
            G038Story::SharedNested => "JUEONY_G038_SHARED_NESTED_STYLE_FIXTURES",
            G038Story::MixedCells => "JUEONY_G038_MIXED_CELL_FIXTURES",
            G038Story::Rectangle => "JUEONY_G038_RECTANGLE_FIXTURES",
            _ => "JUEONY_G038_SYNTHETIC_FIXTURES",
        };
        let (fixture, story_name, body_name, host_text, kind, story_text) = match story {
            G038Story::Footnote => ("footnote-order", "G039 직속 각주", "G039 인접 스타일", "앞😀본문", None, ""),
            G038Story::Endnote => ("endnote-order", "G038 직속 미주", "G039 인접 스타일", "앞😀본문", None, "합성 미주"),
            G038Story::HeaderFooterPair => ("header-footer-order", "G039 직속 홀수", "G038 본문 이웃", "본문", Some(HeaderFooterKind::Header), "합성 머리말"),
            G038Story::Footer => ("footer-order", "G038 직속 꼬리말", "G038 본문 이웃", "본문", Some(HeaderFooterKind::Footer), "합성 꼬리말"),
            G038Story::FlatCell => ("flat-cell-order", "G038 셀 스타일", "G038 첫 스타일", "", None, "셀🙂직접 서식"),
            G038Story::FlatGrid => ("flat-grid-order", "G038 셀 스타일", "G038 첫 스타일", "", None, "셀🙂직접 서식"),
            G038Story::NestedLeaf => ("nested-order", "G038 중첩 셀", "G038 이웃 본문", "", None, "왼쪽"),
            G038Story::NestedPair => ("two-nested-leaves-order", "G038 중첩 셀", "G038 이웃 본문", "", None, "왼쪽"),
            G038Story::SharedNested => ("shared-nested-style-order", "G038 중첩 셀", "G038 이웃 본문", "", None, "왼쪽"),
            G038Story::MixedCells => ("mixed-cell-order", "G038 중첩 셀", "G038 이웃 본문", "", None, "왼쪽"),
            G038Story::Rectangle => ("rectangle-order", "G038 글상자", "G038 본문", "앞🙂", None, "상자🙂"),
        };
        let body_text = if nested_leaf { "다음본문" } else if rectangle { "이웃 본문" } else { "독립 본문" };
        let source = (!paired_stories).then(|| {
            PathBuf::from(std::env::var_os(fixture_env).unwrap()).join(format!("{fixture}.{ext}"))
        });
        let bytes = match &source {
            Some(source) => std::fs::read(source).unwrap(),
            None => g038_paired_story_fixture(format, true),
        };
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();

        let mut reader = jueony_editor_native::open();
        let original = reader.open_document(&bytes).unwrap();
        let definitions = reader.paragraph_style_declarations(original).unwrap();
        let story_style = definitions.iter().find(|(_, name)| name == story_name).unwrap().0;
        let body_style = definitions.iter().find(|(_, name)| name == body_name).unwrap().0;
        assert_eq!(body_style, story_style + 1);
        let visible: Vec<_> = definitions.iter().filter(|(id, _)| *id != 0).collect();
        let rows = |id| u8::try_from(visible.len() - visible.iter().position(|(value, _)| *value == id).unwrap()).unwrap();
        let header = kind.map(|kind| reader.direct_page_header_footer(original, 0, kind).unwrap().unwrap());
        let paired_footer = paired_stories.then(|| {
            assert_eq!(g038_paired_story_references(&bytes), [story_style, body_style]);
            let address = reader.direct_page_header_footer(original, 0, HeaderFooterKind::Footer).unwrap().unwrap();
            assert_eq!(reader.header_footer_text(original, address), Ok("합성 꼬리말"));
            (address, reader.header_footer_alignment(original, address).unwrap())
        });
        let before_footnote = matches!(story, G038Story::Footnote)
            .then(|| reader.page_direct_footnote_style_alignment(original, 0, story_style).unwrap());
        let host = Paragraph { section: 0, index: 0 };
        let body = Paragraph { index: 1, ..host };
        assert_eq!(reader.paragraph_style(original, body), Ok(body_style));
        assert_eq!(reader.paragraph(original, body), Ok(body_text), "input fixture, before any menu command");
        assert_eq!(reader.paragraph(original, host), Ok(host_text), "input fixture, before any menu command");
        let before_endnote = matches!(story, G038Story::Endnote).then(|| {
            let notes = reader.body_notes(original, host).unwrap();
            let [address] = notes.as_slice() else { panic!("fixture must have one direct endnote") };
            assert_eq!(address.kind, jueony_editor_native::note_editing::BodyNoteKind::Endnote);
            let marker = reader.body_note_return_position(original, *address).unwrap();
            assert_eq!(marker, TextPosition { paragraph: host, byte: "앞😀".len() });
            (*address, marker)
        });
        let pages = if before_endnote.is_some() { 0..2 } else { 0..1 };
        let before_page = reader.page_layout(original, pages.clone()).unwrap();
        let rectangle_format = rectangle.then(|| {
            assert_eq!(before_page.total_pages, 1);
            let page = &before_page.pages[0];
            let [textbox] = page.text_boxes.as_slice() else { panic!("expected one visible Rectangle") };
            assert_eq!(textbox.owner.anchor, host);
            assert!(textbox.restorable_selection);
            let runs = textbox.story_runs.expect("owned G091 UTF-16 text runs");
            assert_eq!(runs.utf16_len as usize, story_text.encode_utf16().count());
            let text: String = page.text[runs.first..runs.first + runs.count]
                .iter().map(|run| run.text.as_str()).collect();
            assert_eq!(text, story_text);
            let (id, direct_format) = g038_rectangle_paragraph_reference(&bytes, story_text);
            assert_eq!(id, story_style);
            direct_format
        });
        if matches!(story, G038Story::FlatCell | G038Story::FlatGrid) {
            assert_eq!(before_page.total_pages, 1);
            let page = &before_page.pages[0];
            assert_eq!(page.table_cells.len(), if flat_grid { 2 } else { 1 });
            assert!(page.merged_cells.is_empty());
            let text = page.text.iter().map(|run| run.text.as_str()).collect::<String>();
            assert!(text.contains(story_text), "{text:?}");
            if flat_grid {
                assert!(text.contains("첫 셀"), "{text:?}");
                assert_eq!(g038_grid_cell_references(&bytes, false, None), [(0, 0, body_style), (0, 1, story_style)]);
            }
        }
        let project = |bytes: &[u8]| {
            rhwp_wrap::open_document(bytes).unwrap().project_table_cells(rhwp_wrap::PageRange(0..1)).unwrap()
        };
        let nested_references = |left, right| {
            let right = if shared_nested { left } else if nested_pair { right } else { 0 };
            [(0, 0, left), (0, 1, right), (1, 0, 0), (1, 1, 0)]
        };
        let nested_projection = nested_leaf.then(|| {
            assert_eq!(g038_grid_cell_references(&bytes, true, mixed_cells.then_some(story_style)),
                nested_references(story_style, body_style));
            let projection = project(&bytes);
            let [page] = projection.as_slice() else { panic!("expected one page") };
            assert_eq!(page.cells.len(), 6);
            assert!(page.cells.iter().any(|cell| cell.owner.ancestors.len() == 1
                && cell.model_cell == 0 && !cell.page_fragment && !cell.text.is_empty()));
            if nested_pair {
                assert!(page.cells.iter().any(|cell| cell.owner.ancestors.len() == 1
                    && cell.model_cell == 1 && !cell.page_fragment && !cell.text.is_empty()));
            }
            if mixed_cells {
                let leaf = page.cells.iter().find(|cell| cell.owner.ancestors.len() == 1 && cell.model_cell == 0).unwrap();
                let parent = &leaf.owner.ancestors[0];
                let mut siblings = page.cells.iter().filter(|cell| {
                    cell.owner.anchor == leaf.owner.anchor && cell.owner.ancestors.is_empty()
                        && cell.owner.control == parent.control && cell.model_cell == 1
                });
                let sibling = siblings.next().expect("one visible direct sibling");
                assert!(siblings.next().is_none());
                assert_eq!((&sibling.rows, &sibling.columns), (&(0..1), &(1..2)));
                assert!(!sibling.page_fragment && sibling.text.iter().any(|run| run.paragraph == 0));
            }
            projection
        });
        if before_endnote.is_some() {
            assert_eq!(before_page.total_pages, 2);
            let text = |index: usize| before_page.pages[index].text.iter().map(|run| run.text.as_str()).collect::<String>();
            assert!(!text(0).contains(story_text));
            assert!(text(1).contains(story_text));
        }
        let before_alignment = header.map(|address| reader.header_footer_alignment(original, address).unwrap());
        let verify = |bytes: &[u8], moved| {
            let mut editor = jueony_editor_native::open();
            let saved = editor.open_document(bytes).unwrap();
            let (head, adjacent) = if moved { (body_style, story_style) } else { (story_style, body_style) };
            let list = editor.paragraph_style_declarations(saved).unwrap();
            assert!(list.contains(&(head, story_name.to_owned())));
            assert!(list.contains(&(adjacent, body_name.to_owned())));
            assert_eq!(editor.next_paragraph_style(saved, head), Ok(Some(adjacent)));
            assert_eq!(editor.next_paragraph_style(saved, adjacent), Ok(Some(head)));
            assert_eq!(editor.paragraph_style(saved, body), Ok(adjacent));
            assert_eq!(editor.paragraph(saved, body), Ok(body_text));
            assert_eq!(editor.paragraph(saved, host), Ok(host_text));
            if let Some(direct_format) = &rectangle_format {
                let (id, styles) = g038_rectangle_paragraph_reference(bytes, story_text);
                assert_eq!(id, head);
                assert_eq!(&styles, direct_format);
            }
            if flat_grid {
                assert_eq!(g038_grid_cell_references(bytes, false, None), [(0, 0, adjacent), (0, 1, head)]);
            }
            if let Some(expected) = &nested_projection {
                assert_eq!(g038_grid_cell_references(bytes, true, mixed_cells.then_some(head)),
                    nested_references(head, adjacent));
                assert_eq!(&project(bytes), expected);
            }
            if let Some(header) = header {
                assert_eq!(editor.direct_page_header_footer(saved, 0, header.kind), Ok(Some(header)));
                assert_eq!(editor.header_footer_alignment(saved, header), Ok(before_alignment.unwrap()));
                assert_eq!(editor.header_footer_text(saved, header), Ok(story_text));
                assert_eq!(editor.header_footer_bold(saved, header), Ok(true));
            }
            if let Some((footer, alignment)) = paired_footer {
                assert_eq!(editor.direct_page_header_footer(saved, 0, HeaderFooterKind::Footer), Ok(Some(footer)));
                assert_eq!(editor.header_footer_alignment(saved, footer), Ok(alignment));
                assert_eq!(editor.header_footer_text(saved, footer), Ok("합성 꼬리말"));
                assert_eq!(editor.header_footer_bold(saved, footer), Ok(true));
                assert_eq!(g038_paired_story_references(bytes), [head, adjacent]);
            }
            if let Some(mut expected) = before_footnote {
                expected.style = head;
                let actual = editor.page_direct_footnote_style_alignment(saved, 0, head).unwrap();
                assert_eq!(actual, expected);
                assert_eq!(editor.body_note_text(saved, actual.address),
                    reader.body_note_text(original, expected.address));
            }
            if let Some((address, marker)) = before_endnote {
                assert_eq!(editor.body_notes(saved, host).unwrap(), [address]);
                assert_eq!(editor.body_note_return_position(saved, address), Ok(marker));
                assert_eq!(editor.body_note_text(saved, address), reader.body_note_text(original, address));
            }
            assert_eq!(editor.page_layout(saved, pages.clone()).unwrap(), before_page);
        };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let choose = |button, id| {
            STYLE_ORDER_BUTTON.set(button);
            STYLE_ORDER_ROWS_FROM_END.set(rows(id));
            drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleRename, StyleDialogAnswers {
                path: None, name: None, name_title: super::RENAME_STYLE_TITLE, popup_key: None, step: 1,
            }, 3);
        };
        let check = |moved| verify(&state.preview.borrow().serialize_for_page_approval_test(format), moved);
        if matches!(story, G038Story::FlatCell | G038Story::FlatGrid) || nested_leaf || rectangle {
            let protected_source = source.as_ref().unwrap().with_file_name(format!("{fixture}-protected.{ext}"));
            let protected = std::fs::read(&protected_source).unwrap();
            let input = scratch.path().join(format!("protected.{ext}"));
            std::fs::write(&input, &protected).unwrap();
            state.open_document_path(hwnd, input.clone());
            let before = version();
            let unchanged = state.preview.borrow().serialize_for_page_approval_test(format);
            choose(Some(STYLE_DOWN), story_style);
            assert!(STYLE_ORDER_REJECTED.take());
            assert_eq!(version(), before);
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), unchanged);
            assert_eq!(std::fs::read(input).unwrap(), protected);
            assert_eq!(std::fs::read(protected_source).unwrap(), protected);
        }
        if paired_stories {
            let protected = g038_paired_story_fixture(format, false);
            let input = scratch.path().join(format!("even-footer.{ext}"));
            std::fs::write(&input, &protected).unwrap();
            state.open_document_path(hwnd, input.clone());
            let before = version();
            let unchanged = state.preview.borrow().serialize_for_page_approval_test(format);
            choose(Some(STYLE_DOWN), story_style);
            assert!(STYLE_ORDER_REJECTED.take());
            assert_eq!(version(), before);
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), unchanged);
            assert_eq!(std::fs::read(input).unwrap(), protected);
        }
        for (direction, button, id) in [("up", STYLE_UP, body_style), ("down", STYLE_DOWN, story_style)] {
            let input = scratch.path().join(format!("input-{direction}.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            let before = version();
            choose(None, id);
            assert_eq!(version(), before);
            choose(Some(button), id);
            assert!(!STYLE_ORDER_REJECTED.take(), "{direction}");
            assert_eq!(version().revision, before.revision + 1);
            check(true);
            send_command(hwnd, MenuCommand::Undo);
            check(false);
            let undone = version();
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), undone);
            send_command(hwnd, MenuCommand::Redo);
            assert_eq!(version().revision, undone.revision + 1);
            check(true);

            let copy = scratch.path().join(format!("saved-{direction}.{ext}"));
            FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            verify(&std::fs::read(copy).unwrap(), true);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
        if let Some(source) = source {
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    }

    #[test]
    fn native_paragraph_style_rename_preserves_links_and_updates_export_name() {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
        use jueony_editor_native::{DocumentError, Jueony};

        const OLD: &str = "합성 문단 스타일";
        const NEW: &str = "새 문단 스타일 📝";
        const COPY: &str = "새 문단 스타일 📝 사본";
        fn change_file(hwnd: HWND) {
            let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
            let path = state.preview.borrow().file_path().unwrap().to_path_buf();
            let extension = path.extension().unwrap().to_str().unwrap();
            state.open_document_path(hwnd, path.with_file_name(format!("other.{extension}")));
        }
        fn change_tab(hwnd: HWND) {
            let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
            let path = state.preview.borrow().file_path().unwrap().to_path_buf();
            let extension = path.extension().unwrap().to_str().unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.with_file_name(format!("other.{extension}")))));
        }

        crate::window::window_tabs_test::on_worker_desktop("native_paragraph_style_rename_preserves_links_and_updates_export_name", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let mut editor = jueony_editor_native::open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { index: 1, ..first };
            let at = TextPosition { paragraph: first, byte: 0 };
            let blank = editor.create_document().unwrap();
            let (created, id) = editor.create_paragraph_style(blank, 0, OLD).unwrap();
            let next = editor.paragraph_style_declarations(created).unwrap().iter()
                .find(|(_, name)| name == "본문").unwrap().0;
            let linked = editor.set_next_paragraph_style(created, id, next).unwrap();
            let body = editor.paste_body(linked, at, at, "합성 본문\n이웃 문단").unwrap().version;
            let body = editor.set_paragraph_style(body, first, id).unwrap();
            let body = editor.set_paragraph_style(body, second, id).unwrap();
            let marked = editor.set_body_underline(body, TextRange { paragraph: first, bytes: 0..3 }, true).unwrap();
            let canonical = editor.encode_document(marked, DocumentFormat::Hwpx).unwrap();
            let marked = editor.open_document(&canonical).unwrap();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("rename-source.{ext}"));
                let other = scratch.path().join(format!("other.{ext}"));
                let bytes = editor.encode_document(marked, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                std::fs::write(&other, &bytes).unwrap();
                let native = editor.open_file(input.clone()).unwrap();
                assert_eq!(editor.rename_paragraph_style(native, 0, NEW), Err(DocumentError::Unsupported));
                assert_eq!(editor.rename_paragraph_style(native, id, OLD), Err(DocumentError::InvalidRange));
                assert_eq!(editor.rename_paragraph_style(native, id, "본문"), Err(DocumentError::InvalidRange));
                assert_eq!(editor.rename_paragraph_style(native, id, " Normal "), Err(DocumentError::InvalidRange));
                state.open_document_path(hwnd, input.clone());
                unsafe {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, SetFocus};
                    let _ = SetActiveWindow(hwnd);
                    let _ = SetFocus(Some(hwnd));
                    assert_eq!(GetFocus(), hwnd);
                }
                let version = || state.preview.borrow().page_with_version().unwrap().0;
                let before = version();
                let rename = |name| drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleRename, StyleDialogAnswers {
                    path: None, name, name_title: super::RENAME_STYLE_TITLE, popup_key: None, step: 1,
                }, 3);
                operate_popup(hwnd, MenuCommand::ParagraphStyleRename, None);
                rename(None);
                assert_eq!(version(), before);
                assert_eq!(STYLE_DIALOG_INITIAL.take(), OLD);
                assert_eq!(STYLE_DIALOG_CONTEXT.take(), format!("{OLD} (#{id}) · 다음 본문 (#{next})"));
                rename(Some("본문"));
                assert_eq!(version(), before);
                assert!(state.preview.borrow().notice().unwrap().contains("중복"));
                STYLE_DIALOG_BEFORE_REPLY.set(Some(move_selection));
                rename(Some(NEW));
                assert_eq!(version(), before);
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), before);
                STYLE_DIALOG_BEFORE_REPLY.set(Some(change_file));
                rename(Some(NEW));
                assert_eq!(state.preview.borrow().file_path(), Some(other.as_path()));
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                let other_version = version();
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), other_version);
                state.open_document_path(hwnd, input.clone());
                let old_tab = state.active_document_tab();
                STYLE_DIALOG_BEFORE_REPLY.set(Some(change_tab));
                rename(Some(NEW));
                assert_ne!(state.active_document_tab(), old_tab);
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                state.open_document_path(hwnd, input.clone());
                let before = version();
                RENAME_CONFIRM.set(Some((false, None)));
                rename(Some(NEW));
                assert!(RENAME_CONFIRM.take().is_none());
                assert_eq!(version(), before);
                RENAME_CONFIRM.set(Some((true, Some(change_tab))));
                rename(Some(NEW));
                assert!(RENAME_CONFIRM.take().is_none());
                assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                state.open_document_path(hwnd, input.clone());
                let before = version();
                RENAME_CONFIRM.set(Some((true, None)));
                rename(Some(NEW));
                assert!(RENAME_CONFIRM.take().is_none());
                let updated = version();
                assert_eq!(updated.revision, before.revision + 1);
                let check = |editor: &mut Jueony, label, name: &str| {
                    let path = scratch.path().join(format!("rename-{label}.{ext}"));
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let reopened = editor.open_file(path).unwrap();
                    assert!(editor.paragraph_style_declarations(reopened).unwrap().contains(&(id, name.to_owned())));
                    assert_eq!(editor.next_paragraph_style(reopened, id), Ok(Some(next)));
                    for para in [first, second] {
                        assert_eq!(editor.paragraph_style(reopened, para), Ok(id));
                        assert_eq!(editor.paragraph_geometry(reopened, para), editor.paragraph_geometry(native, para));
                    }
                    assert_eq!(editor.paragraph(reopened, first), Ok("합성 본문"));
                    assert_eq!(editor.paragraph(reopened, second), Ok("이웃 문단"));
                    assert_eq!(editor.body_underline_at(reopened, at), Ok(BodyUnderline::Single));
                };
                check(&mut editor, "applied", NEW);
                send_command(hwnd, MenuCommand::Undo);
                check(&mut editor, "undo", OLD);
                send_command(hwnd, MenuCommand::Redo);
                check(&mut editor, "redo", NEW);
                let current = version();
                let copy_path = scratch.path().join(format!("renamed-copy-{ext}.hwpx"));
                FORM_SAVE_REQUEST.set(Some((copy_path.clone(), false)));
                STYLE_ORDER_ROWS_FROM_END.set(rows_for_last_paragraph_style(&editor, native));
                drive_style_dialogs(hwnd, MenuCommand::ExportParagraphStyle, StyleDialogAnswers {
                    path: None, name: Some(COPY), name_title: EXPORT_NAME_TITLE, popup_key: None, step: 1,
                }, 3);
                assert_eq!(STYLE_DIALOG_INITIAL.take(), COPY);
                assert!(FORM_SAVE_REQUEST.take().is_none());
                let copy = editor.open_file(copy_path).unwrap_or_else(|error| {
                    panic!("{ext}: {error:?}, {:?}", state.preview.borrow().notice())
                });
                assert_eq!(editor.paragraph_style_declarations(copy).unwrap().last().unwrap().1, COPY);
                assert_eq!(version(), current);
                assert!(std::fs::read(input).unwrap() == bytes);
                assert!(std::fs::read(other).unwrap() == bytes);
            }
        });
    }

    #[test]
    fn native_style_export_save_dialog_and_import_roundtrip() {
        on_test_desktop("StyleExport", |_| {
            use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            // The inactive desktop cannot read the system cursor. Track the real
            // popup from a fixed point while leaving the input desktop alone.
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let original = editor.paragraph_style(blank, paragraph).unwrap();
            let catalog = editor.paragraph_style_declarations(blank).unwrap();
            let (index, (style, _)) = catalog.iter().enumerate().find(|(_, (_, name))| name == "본문").unwrap();
            assert!(index < 9);
            let key = b'1' + index as u8;
            let blank_shape = editor.paragraph_geometry(blank, paragraph).unwrap();
            let input_target = scratch.path().join("target.hwp");
            let body = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "대상 📝",
            }).unwrap();
            std::fs::write(&input_target, editor.encode_document(body, DocumentFormat::Hwp).unwrap()).unwrap();
            let source = editor.replace_text(ReplaceText {
                version: body, range: TextRange { paragraph, bytes: 0.."대상 📝".len() }, replacement: "원본 비공개 문장",
            }).unwrap();
            let source = editor.set_paragraph_style(source, paragraph, *style).unwrap();
            let shape = editor.paragraph_geometry(source, paragraph).unwrap();
            assert_ne!(shape, blank_shape);
            let source_path = scratch.path().join("source.hwpx");
            let source_bytes = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
            std::fs::write(&source_path, &source_bytes).unwrap();
            state.open_document_path(hwnd, source_path.clone());
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            let copy_path = scratch.path().join("스타일 사본.hwpx");
            const NAME: &str = "외부 공유 스타일";
            let export = |path: &Path, cancel| {
                FORM_SAVE_REQUEST.set(Some((path.to_path_buf(), cancel)));
                drive_style_dialogs(hwnd, MenuCommand::ExportParagraphStyle, StyleDialogAnswers {
                    path: None, name: Some(NAME), name_title: EXPORT_NAME_TITLE, popup_key: Some(key), step: 1,
                }, 3);
                assert!(FORM_SAVE_REQUEST.take().is_none(), "native save dialog was opened");
                assert_eq!(revision(), before);
                assert_eq!(state.preview.borrow().file_path(), Some(source_path.as_path()));
            };
            operate_popup(hwnd, MenuCommand::ExportParagraphStyle, None);
            assert_eq!(revision(), before);
            export(&copy_path, true);
            assert!(!copy_path.exists());
            export(&source_path, false);
            assert!(state.preview.borrow().notice().unwrap().contains("같은 이름"));
            assert!(std::fs::read(&source_path).unwrap() == source_bytes);
            export(&copy_path, false);
            assert!(state.preview.borrow().notice().unwrap().contains("저장했습니다"));
            let saved_copy = std::fs::read(&copy_path).unwrap();
            export(&copy_path, false);
            assert!(state.preview.borrow().notice().unwrap().contains("같은 이름"));
            assert!(std::fs::read(&copy_path).unwrap() == saved_copy);
            let copy = editor.open_file(copy_path.clone()).unwrap();
            assert_eq!(editor.paragraph(copy, paragraph), Ok(""));
            let paragraphs = editor.paragraph_style_declarations(copy).unwrap();
            let (copy_id, copy_name) = paragraphs.last().unwrap();
            assert_eq!(copy_name, NAME);
            let characters = editor.character_style_declarations(copy).unwrap();
            let trailing_rows = u8::try_from(characters.len() + 1).unwrap();
            let copy_next = editor.next_paragraph_style(copy, *copy_id).unwrap();

            // Use the actual published bytes and source ID independently of
            // the popup. This separates a resource mismatch from a wrong row.
            let target_bytes = std::fs::read(&input_target).unwrap();
            let mut direct = jueony_editor_native::open();
            let direct_target = direct.open_document(&target_bytes).unwrap();
            let direct_result = direct.import_paragraph_style(direct_target, &saved_copy, *copy_id, IMPORTED);
            eprintln!("N011 published HWPX style id={copy_id}, next={copy_next:?}, trailing character rows={}, direct HWP import={direct_result:?}",
                characters.len());
            let (direct_version, direct_id) = direct_result.expect("published HWPX paragraph style must reuse HWP resources");
            let direct_next = direct.next_paragraph_style(direct_version, direct_id).unwrap();
            if copy_next == Some(*copy_id) {
                assert_eq!(direct_next, Some(direct_id));
            }
            assert_eq!(direct.paragraph(direct_version, paragraph), Ok("대상 📝"));

            state.open_document_path(hwnd, input_target.clone());
            let target = revision();
            const IMPORTED: &str = "다시 가져온 문단 스타일";
            STYLE_ORDER_ROWS_FROM_END.set(trailing_rows);
            drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
                path: Some(copy_path.to_str().unwrap().to_owned()), name: Some(IMPORTED),
                name_title: IMPORT_NAME_TITLE, popup_key: None, step: 0,
            }, 3);
            assert_eq!(STYLE_DIALOG_INITIAL.take(), NAME, "import popup chose a different source declaration");
            assert_eq!(revision().revision, target.revision + 1, "{:?}", state.preview.borrow().notice());
            shortcut(state, hwnd, VK_RIGHT.0, false, true);
            let seen = choose_in_style_dialog(hwnd, StylePick::Last, None);
            assert_eq!(seen.rows.last().map(String::as_str), Some(IMPORTED));
            assert_eq!(revision().revision, target.revision + 2);
            let verify = |editor: &mut jueony_editor_native::Jueony, filename: &str, geometry, declared, linked| {
                let path = scratch.path().join(filename);
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let reopened = editor.open_file(path).unwrap();
                assert_eq!(editor.paragraph_geometry(reopened, paragraph), Ok(geometry));
                assert_eq!(editor.paragraph(reopened, paragraph), Ok("대상 📝"));
                let candidate = editor.paragraph_style_declarations(reopened).unwrap()
                    .into_iter().find(|(_, name)| name == IMPORTED);
                assert_eq!(candidate.is_some(), declared);
                let expected = if linked { candidate.unwrap().0 } else { original };
                assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(expected));
            };
            verify(&mut editor, "applied.hwp", shape, true, true);
            send_command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo-application.hwp", blank_shape, true, false);
            send_command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo-import.hwp", blank_shape, false, false);
            assert!(std::fs::read(source_path).unwrap() == source_bytes);
            assert_eq!(std::fs::read(input_target).unwrap(), target_bytes);
            assert_custom_hwpx_paragraph_style_copy(&window, scratch.path());
            assert_portable_paragraph_pair_export(&window, scratch.path());
            assert_paragraph_outline_binding_exchange(&window, scratch.path());
            assert_portable_paragraph_style_chain(&window, scratch.path());
            assert_portable_character_style_exchange(&window, scratch.path());
        });
    }

    const PORTABLE_PAIR_BORDER: [u8; 3] = [22, 85, 132];
    const PORTABLE_PAIR_BACKGROUND: [u8; 3] = [232, 241, 250];

    fn assert_paragraph_outline_binding_exchange(window: &Window, scratch: &Path) {
        use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, VIEW_BACKUP_REQUEST};

        let hwnd = window.hwnd;
        let state = &window.state;
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let choose = |command, path: &Path, cancel| {
            VIEW_BACKUP_REQUEST.set(Some((path.to_owned(), cancel)));
            send_command(hwnd, command);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };
        let binding_path = |ext| scratch.join(format!("paragraph-outline-binding-{ext}.json"));
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = jueony_editor_native::open();
        let mut source_ids = Vec::new();
        for ext in ["hwp", "hwpx"] {
            let source = scratch.join(format!("portable-pair-source.{ext}"));
            let bytes = std::fs::read(&source).unwrap();
            let reference = editor.open_document(&bytes).unwrap();
            let source_id = editor.paragraph_outline(reference, paragraph).unwrap().definition_id;
            source_ids.push(source_id);
            state.open_document_path(hwnd, source.clone());
            let before = version();
            let binding = binding_path(ext);
            choose(MenuCommand::ExportParagraphOutlineBinding, &binding, true);
            assert!(!binding.exists());
            choose(MenuCommand::ExportParagraphOutlineBinding, &binding, false);
            let exported = std::fs::read(&binding).unwrap_or_else(|error| {
                panic!("{ext}: {error}, {:?}", state.preview.borrow().notice())
            });
            let packet: serde_json::Value = serde_json::from_slice(&exported).unwrap();
            assert_eq!(packet["format"], "jueony-outline-binding");
            assert_eq!(packet["version"], 1);
            assert_eq!(packet["sourceDefinitionId"], source_id);
            assert_eq!(packet["level"], 6);
            assert_eq!(packet["definition"]["heads"].as_array().unwrap().len(), 7);
            assert_eq!(packet["definition"]["level_start_numbers"], serde_json::json!([1, 1, 1, 1, 1, 1, 23]));
            // Independently computed with the archived JS field order and JSON.stringify.
            assert_eq!(packet["definitionSha256"], "d7ece72f3c2eeda8ba75b0a25da3cfb48128b33749ceb0aa29eb57c92b326659");
            assert_eq!(editor.export_paragraph_outline_binding(reference, paragraph, &binding),
                Err(jueony_editor_native::FileError::TargetExists));
            assert_eq!(std::fs::read(&binding).unwrap(), exported);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            assert_eq!(version(), before);
        }

        for (source_slot, source_ext, format, ext) in [
            (1, "hwpx", DocumentFormat::Hwp, "hwp"),
            (0, "hwp", DocumentFormat::Hwpx, "hwpx"),
        ] {
            let target = scratch.join(format!("portable-pair-target.{ext}"));
            let target_bytes = std::fs::read(&target).unwrap();
            let reference = editor.open_document(&target_bytes).unwrap();
            let original = editor.paragraph_outline(reference, paragraph).unwrap();
            assert_ne!(source_ids[source_slot], original.definition_id);
            state.open_document_path(hwnd, target.clone());
            state.preview.borrow_mut().apply_paragraph_outline(paragraph, Some(1)).unwrap();
            let before = version();
            let encode = || state.preview.borrow().serialize_for_page_approval_test(format);
            let unchanged = encode();
            let input = binding_path(source_ext);
            let input_bytes = std::fs::read(&input).unwrap();
            let mut mismatch: serde_json::Value = serde_json::from_slice(&input_bytes).unwrap();
            mismatch["definition"]["level_start_numbers"][6] = serde_json::json!(24);
            let invalid = scratch.join(format!("paragraph-outline-tampered-{ext}.json"));
            std::fs::write(&invalid, serde_json::to_vec(&mismatch).unwrap()).unwrap();
            let command = MenuCommand::ImportParagraphOutlineBinding;
            choose(command, &invalid, false);
            assert_eq!(version(), before);
            assert_eq!(encode(), unchanged);
            mismatch["definitionSha256"] = serde_json::json!("3687ee22e23d7d400ccee61a0158d1d97f9216427cc80b5577abd09dafbe7323");
            let mismatched = scratch.join(format!("paragraph-outline-different-{ext}.json"));
            std::fs::write(&mismatched, serde_json::to_vec(&mismatch).unwrap()).unwrap();
            choose(command, &mismatched, false);
            choose(command, &input, true);
            assert_eq!(version(), before);
            assert_eq!(encode(), unchanged);

            choose(command, &input, false);
            let applied = version();
            assert_eq!(applied.revision, before.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
            choose(command, &input, false);
            assert_eq!(version(), applied);
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(encode(), unchanged);
            send_command(hwnd, MenuCommand::Redo);
            let output = scratch.join(format!("paragraph-outline-restored.{ext}"));
            FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph_outline(reopened, paragraph), Ok(original));
            assert_eq!(editor.paragraph(reopened, paragraph), editor.paragraph(reference, paragraph));
            assert_eq!(editor.paragraph_style(reopened, paragraph), editor.paragraph_style(reference, paragraph));
            assert_eq!(editor.paragraph_numbering_definition_count(reopened), editor.paragraph_numbering_definition_count(reference));
            assert_eq!(std::fs::read(target).unwrap(), target_bytes);
            assert_eq!(std::fs::read(input).unwrap(), input_bytes);
        }
    }

    fn assert_portable_paragraph_pair_export(window: &Window, scratch: &Path) {
        use crate::file_dialog::modal_test::VIEW_BACKUP_REQUEST;

        let hwnd = window.hwnd;
        let state = &window.state;
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let (version, first) = editor.create_paragraph_style(blank, 0, "합성 휴대 문단 앞").unwrap();
        let (version, second) = editor.create_paragraph_style(version, first, "합성 휴대 문단 뒤").unwrap();
        let version = editor.set_next_paragraph_style(version, first, second).unwrap();
        let cycle = editor.set_next_paragraph_style(version, second, first).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let cycle = editor.replace_text(ReplaceText {
            version: cycle, range: TextRange { paragraph, bytes: 0..0 }, replacement: "패키지에 넣지 않을 본문",
        }).unwrap();
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let command = MenuCommand::ExportPortableParagraphStyles;

        let canonical = editor.encode_document(cycle, DocumentFormat::Hwpx).unwrap();
        let geometry = jueony_editor_native::ParagraphGeometry {
            margin_left: 4320, margin_right: 2400, indent: -750, spacing_before: 0, spacing_after: 0,
        };
        let (authored_source, source_resources) = author_portable_pair_with_tabs(
            &mut editor, &canonical, &[first, second], geometry, false,
        );
        let (authored_target, target_resources) = author_portable_pair_with_tabs(
            &mut editor, &canonical, &[first, second], geometry, true,
        );
        assert_ne!(source_resources.tab, target_resources.tab);
        assert_ne!(source_resources.paragraph_border, target_resources.paragraph_border);
        assert_ne!(source_resources.character_border, target_resources.character_border);
        assert_ne!(source_resources.character_shape, target_resources.character_shape);
        let (unrepresentable, _) = author_portable_pair_with_tabs(
            &mut editor, &canonical, &[first, second],
            jueony_editor_native::ParagraphGeometry { margin_left: 4321, ..geometry }, false,
        );
        let rejected_geometry = scratch.join("portable-geometry-rejected.json");
        assert_eq!(editor.export_portable_paragraph_pair(unrepresentable, second, &rejected_geometry),
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::Unsupported)));
        assert!(!rejected_geometry.exists());
        let source_base = editor.encode_document(authored_source, DocumentFormat::Hwpx).unwrap();
        let target_base = editor.encode_document(authored_target, DocumentFormat::Hwpx).unwrap();
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let (bytes, outline_id) = author_portable_pair_outline(&mut editor, &source_base, second, format, false);
            let source = scratch.join(format!("portable-pair-source.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            state.open_document_path(hwnd, source.clone());
            let before = version();

            let changed = scratch.join(format!("portable-pair-stale-{ext}.json"));
            VIEW_BACKUP_REQUEST.set(Some((changed.clone(), false)));
            choose_last_popup_entry(hwnd, command, Some(move_selection));
            assert!(VIEW_BACKUP_REQUEST.take().is_some());
            assert!(!changed.exists());
            assert_eq!(version(), before);
            assert!(state.preview.borrow().notice().unwrap().contains("변경"));

            let cancelled = scratch.join(format!("portable-pair-cancelled-{ext}.json"));
            VIEW_BACKUP_REQUEST.set(Some((cancelled.clone(), true)));
            choose_last_popup_entry(hwnd, command, None);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
            assert!(!cancelled.exists());

            let output = scratch.join(format!("portable-pair-{ext}.json"));
            let authored = editor.open_file(source.clone()).unwrap();
            assert_eq!(editor.next_paragraph_style(authored, second), Ok(Some(first)));
            assert_eq!(editor.next_paragraph_style(authored, first), Ok(Some(second)));
            let outline = editor.paragraph_outline(authored, paragraph).unwrap();
            assert_eq!((outline.level, outline.definition_id), (Some(6), outline_id), "{format:?}");
            let direct = scratch.join(format!("portable-pair-direct-{ext}.json"));
            editor.export_portable_paragraph_pair(authored, second, &direct)
                .unwrap_or_else(|error| panic!("{format:?}: direct export for stored styles {second} -> {first}: {error:?}"));
            VIEW_BACKUP_REQUEST.set(Some((output.clone(), false)));
            choose_last_popup_entry(hwnd, command, None);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
            let json = std::fs::read(&output).unwrap_or_else(|error| {
                panic!("{format:?}: {error}, {:?}", state.preview.borrow().notice())
            });
            assert_eq!(json, std::fs::read(direct).unwrap());
            let styles = jueony_editor_native::workspaces::read_portable_paragraph_pair(&json).unwrap();
            assert_eq!((styles[0].name.as_str(), styles[0].next_package_index), ("합성 휴대 문단 뒤", 1));
            assert_eq!((styles[1].name.as_str(), styles[1].next_package_index), ("합성 휴대 문단 앞", 0));
            let typed: serde_json::Value = serde_json::from_slice(&json).unwrap();
            for item in typed["styles"].as_array().unwrap() {
                assert_eq!(item["type"], 0);
                assert_eq!(item["char"]["fontFamilies"].as_array().unwrap().len(), 7);
                assert_eq!(item["para"]["lineSpacingType"], "Percent");
                let character_line = serde_json::json!({ "type": 1, "width": 8, "color": "#91361a" });
                assert_eq!(item["char"]["decoration"], serde_json::json!({
                    "borderLeft": character_line, "borderRight": character_line,
                    "borderTop": character_line, "borderBottom": character_line,
                    "fillType": "solid", "fillColor": "#f8e6d0",
                    "patternColor": "#000000", "patternType": -1,
                }));
                assert_eq!(item["para"]["marginLeft"], serde_json::json!(28.8));
                assert_eq!(item["para"]["marginRight"], 16);
                assert_eq!(item["para"]["indent"], -5);
                let side = serde_json::json!({ "type": 1, "width": 8, "color": "#165584" });
                assert_eq!(item["para"]["decoration"], serde_json::json!({
                    "borderLeft": side, "borderRight": side, "borderTop": side, "borderBottom": side,
                    "fillType": "solid", "fillColor": "#e8f1fa",
                    "patternColor": "#000000", "patternType": -1, "borderSpacing": [0, 0, 0, 0],
                }));
                assert_eq!(item["para"]["tabs"], serde_json::json!({
                    "autoLeft": true, "autoRight": false,
                    "stops": [
                        { "position": 3600, "type": 1, "fill": 2 },
                        { "position": 7200, "type": 3, "fill": 3 },
                    ],
                }));
                let count = if format == DocumentFormat::Hwpx { 10 } else { 7 };
                let levels: Vec<_> = (0..count).map(|index| {
                    let level = index.min(6) + 1;
                    serde_json::json!({
                        "attributes": 8, "numberFormat": 0, "widthAdjust": 0, "textDistance": 50,
                        "marker": null, "format": format!("(^{level})"),
                        "start": if level == 7 { 23 } else { 1 },
                    })
                }).collect();
                assert_eq!(item["para"]["outline"], serde_json::json!({
                    "level": 6, "definition": { "start": 1, "levels": levels },
                }), "{format:?}");
                assert!(item.get("styleId").is_none());
            }
            let mut malformed = typed;
            malformed["styles"][0]["char"]["decoration"]["borderSpacing"] = serde_json::json!([0, 0, 0, 0]);
            let malformed = serde_json::to_vec(&malformed).unwrap();
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(&malformed).is_err());
            assert!(!String::from_utf8_lossy(&json).contains("패키지에 넣지 않을 본문"));
            assert_eq!(version(), before);
            let no_clobber = scratch.join(format!("portable-pair-existing-{ext}.json"));
            std::fs::write(&no_clobber, b"existing JSON file").unwrap();
            let input = editor.open_file(source.clone()).unwrap();
            assert_eq!(editor.export_portable_paragraph_pair(input, second, &no_clobber),
                Err(jueony_editor_native::FileError::TargetExists));
            assert_eq!(std::fs::read(no_clobber).unwrap(), b"existing JSON file");
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            let json = String::from_utf8(json).unwrap();
            let duplicate = json.replacen(
                "\"position\": 3600", "\"position\": 3600, \"position\": 3610", 1,
            );
            assert!(duplicate.contains("\"position\": 3600, \"position\": 3610"));
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(duplicate.as_bytes()).is_err());
            let duplicate_width = json.replacen("\"width\": 8", "\"width\": 8, \"width\": 9", 1);
            assert_ne!(duplicate_width, json);
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(duplicate_width.as_bytes()).is_err());
            let no_fill = json.replacen("\"fillType\": \"solid\"", "\"fillType\": \"none\"", 1);
            assert_ne!(no_fill, json);
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(no_fill.as_bytes()).is_err());
            let omitted_marker = json.replacen("\"marker\": null,", "", 1);
            assert_ne!(omitted_marker, json);
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(omitted_marker.as_bytes()).is_err());

            let target = scratch.join(format!("portable-pair-target.{ext}"));
            let (target_bytes, target_outline_id) =
                author_portable_pair_outline(&mut editor, &target_base, second, format, true);
            assert_ne!(target_outline_id, outline_id);
            std::fs::write(&target, target_bytes).unwrap();
            state.open_document_path(hwnd, target.clone());
            assert_portable_paragraph_pair_import(
                window, scratch, format, ext, &target, &output, target_resources, geometry, target_outline_id,
            );
        }

        let (paragraph_shape, _) = editor.paragraph_style_shape_ids(cycle, second).unwrap();
        let unsupported_shape = rewrite_style_header(
            &editor.encode_document(cycle, DocumentFormat::Hwpx).unwrap(), |mut header| {
                let xml = roxmltree::Document::parse(&header).unwrap();
                let wanted = paragraph_shape.to_string();
                let shape = xml.descendants().find(|node| {
                    node.has_tag_name("paraPr") && node.attribute("id") == Some(wanted.as_str())
                }).unwrap();
                let condense = shape.attribute_node("condense").unwrap().range_value();
                header.replace_range(condense, "10");
                header
            },
        );
        let invalid_source = scratch.join("portable-unsupported-shape.hwpx");
        std::fs::write(&invalid_source, &unsupported_shape).unwrap();
        state.open_document_path(hwnd, invalid_source.clone());
        let before = version();
        let invalid_output = scratch.join("portable-unsupported-shape.json");
        VIEW_BACKUP_REQUEST.set(Some((invalid_output.clone(), false)));
        choose_last_popup_entry(hwnd, command, None);
        assert!(VIEW_BACKUP_REQUEST.take().is_none());
        assert!(!invalid_output.exists());
        assert_eq!(version(), before);
        assert_eq!(std::fs::read(invalid_source).unwrap(), unsupported_shape);

        let broken = editor.set_next_paragraph_style(cycle, first, first).unwrap();
        let bytes = editor.encode_document(broken, DocumentFormat::Hwpx).unwrap();
        let broken = editor.open_document(&bytes).unwrap();
        let rejected = scratch.join("portable-single-link-output.json");
        assert_eq!(editor.export_portable_paragraph_pair(broken, second, &rejected),
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::Unsupported)));
        assert!(!rejected.exists());
    }

    fn assert_portable_paragraph_style_chain(window: &Window, scratch: &Path) {
        use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, VIEW_BACKUP_REQUEST};

        let state = &window.state;
        let hwnd = window.hwnd;
        let revision = || state.preview.borrow().page_with_version().unwrap().0;
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "스타일 밖의 본문",
        }).unwrap();
        const NAMES: [&str; 4] = ["합성 독립", "합성 셋째", "합성 둘째", "합성 첫째"];
        let (version, single) = editor.create_paragraph_style(version, 0, NAMES[0]).unwrap();
        let (version, third) = editor.create_paragraph_style(version, 0, NAMES[1]).unwrap();
        let (version, second) = editor.create_paragraph_style(version, 0, NAMES[2]).unwrap();
        let (version, first) = editor.create_paragraph_style(version, 0, NAMES[3]).unwrap();
        let version = editor.set_next_paragraph_style(version, single, single).unwrap();
        let version = editor.set_next_paragraph_style(version, first, second).unwrap();
        let version = editor.set_next_paragraph_style(version, second, third).unwrap();
        let version = editor.set_next_paragraph_style(version, third, second).unwrap();
        let canonical = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let geometry = jueony_editor_native::ParagraphGeometry {
            margin_left: 4320, margin_right: 2400, indent: -750, spacing_before: 0, spacing_after: 0,
        };
        let (authored, _) = author_portable_pair_with_tabs(
            &mut editor, &canonical, &[single, third, second, first], geometry, false,
        );
        let import = |path: &Path| import_portable_style_via_menu(hwnd, path, true);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(authored, format).unwrap();
            let source = scratch.join(format!("style-chain-source.{ext}"));
            let target = scratch.join(format!("style-chain-target.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            std::fs::write(&target, &bytes).unwrap();
            let stored = editor.open_document(&bytes).unwrap();
            let single_path = scratch.join(format!("style-single-{ext}.json"));
            editor.export_portable_paragraph_styles(stored, single, &single_path).unwrap();
            let singleton = std::fs::read(&single_path).unwrap();
            let entries = jueony_editor_native::workspaces::read_portable_paragraph_styles(&singleton).unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!((entries[0].name.as_str(), entries[0].next_package_index), (NAMES[0], 0));
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(&singleton).is_err());
            let independent = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.import_portable_paragraph_pair(independent, &single_path),
                Err(jueony_editor_native::DocumentError::Unsupported));
            let (singleton_imported, ids) = editor.import_portable_paragraph_styles(independent, &single_path).unwrap();
            assert_eq!(ids.len(), 1);
            let single_readback = editor.encode_document(singleton_imported, format).unwrap();
            let single_readback = editor.open_document(&single_readback).unwrap();
            assert_eq!(editor.next_paragraph_style(single_readback, ids[0]), Ok(Some(ids[0])));

            state.open_document_path(hwnd, source.clone());
            let package = scratch.join(format!("style-chain-{ext}.json"));
            VIEW_BACKUP_REQUEST.set(Some((package.clone(), false)));
            choose_last_popup_entry(hwnd, MenuCommand::ExportPortableParagraphStyles, None);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
            let bytes_json = std::fs::read(&package).unwrap_or_else(|error| {
                panic!("{ext}: {error}, {:?}", state.preview.borrow().notice())
            });
            let entries = jueony_editor_native::workspaces::read_portable_paragraph_styles(&bytes_json).unwrap();
            let order: Vec<_> = entries.iter().map(|entry| (entry.name.as_str(), entry.next_package_index)).collect();
            assert_eq!(order, [(NAMES[3], 1), (NAMES[2], 2), (NAMES[1], 1)]);
            assert!(!String::from_utf8_lossy(&bytes_json).contains("스타일 밖의 본문"));

            state.open_document_path(hwnd, target.clone());
            let before = revision();
            let encode = || state.preview.borrow().serialize_for_page_approval_test(format);
            let original_bytes = encode();
            let original = editor.paragraph_style_declarations(stored).unwrap();
            let first_new = original.len() + editor.character_style_declarations(stored).unwrap().len();
            let new_ids = [first_new, first_new + 1, first_new + 2].map(|id| u8::try_from(id).unwrap());
            let mut malformed: serde_json::Value = serde_json::from_slice(&bytes_json).unwrap();
            malformed["styles"][2]["next"] = serde_json::json!(3);
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_styles(&serde_json::to_vec(&malformed).unwrap()).is_err());
            malformed["styles"][2]["next"] = serde_json::json!(1);
            malformed["styles"][2]["char"]["fontFamilies"][0] = serde_json::json!("존재하지 않는 합성 글꼴");
            let mismatch = scratch.join(format!("style-chain-mismatch-{ext}.json"));
            std::fs::write(&mismatch, serde_json::to_vec(&malformed).unwrap()).unwrap();
            import(&mismatch);
            assert_eq!(revision(), before);
            assert_eq!(encode(), original_bytes);

            import(&package);
            assert_eq!(revision().revision, before.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(encode(), original_bytes);
            send_command(hwnd, MenuCommand::Redo);
            let output = scratch.join(format!("style-chain-imported.{ext}"));
            FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            let reopened = editor.open_file(output).unwrap();
            let declarations = editor.paragraph_style_declarations(reopened).unwrap();
            assert_eq!(&declarations[..original.len()], original.as_slice());
            assert_eq!(declarations.len(), original.len() + 3);
            for (slot, (old, next)) in [(first, 1), (second, 2), (third, 1)].into_iter().enumerate() {
                let id = new_ids[slot];
                assert_eq!(declarations[original.len() + slot], (id, format!("{} (가져옴 1)", NAMES[3 - slot])));
                assert_eq!(editor.next_paragraph_style(reopened, id), Ok(Some(new_ids[next])));
                assert_eq!(editor.paragraph_style_shape_ids(reopened, id), editor.paragraph_style_shape_ids(stored, old));
                assert_eq!(editor.next_paragraph_style(reopened, old), editor.next_paragraph_style(stored, old));
            }
            assert_eq!(editor.paragraph(reopened, paragraph), editor.paragraph(stored, paragraph));
            assert_eq!(editor.paragraph_style(reopened, paragraph), editor.paragraph_style(stored, paragraph));
            assert_eq!(std::fs::read(target).unwrap(), bytes);
        }
    }


    fn assert_portable_character_style_exchange(window: &Window, scratch: &Path) {
        use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, VIEW_BACKUP_REQUEST};

        const NAME: &str = "합성 휴대 글자";
        let state = &window.state;
        let hwnd = window.hwnd;
        let revision = || state.preview.borrow().page_with_version().unwrap().0;
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let (styled, id) = editor.create_paragraph_style(blank, 0, NAME).unwrap();
        let styled = editor.replace_text(ReplaceText {
            version: styled, range: TextRange { paragraph, bytes: 0..0 }, replacement: "글자 스타일과 별개인 본문",
        }).unwrap();
        let canonical = editor.encode_document(styled, DocumentFormat::Hwpx).unwrap();
        let geometry = jueony_editor_native::ParagraphGeometry {
            margin_left: 4320, margin_right: 2400, indent: -750, spacing_before: 0, spacing_after: 0,
        };
        let mut author = |shifted, size: Option<u16>| {
            let (version, resources) = author_portable_pair_with_tabs(&mut editor, &canonical, &[id], geometry, shifted);
            let native = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
            let size = size.map(|value| value.to_string());
            let header = rewrite_style_header(&native, |mut header| {
                let xml = roxmltree::Document::parse(&header).unwrap();
                let id = id.to_string();
                let style = xml.descendants().find(|node| {
                    node.has_tag_name("style") && node.attribute("id") == Some(id.as_str())
                }).unwrap();
                let mut edits = [("type", "CHAR"), ("paraPrIDRef", "0"), ("nextStyleIDRef", "0")].map(|(key, value)| {
                    (style.attribute_node(key).unwrap().range_value(), value)
                }).to_vec();
                if let Some(height) = &size {
                    let shape = style.attribute("charPrIDRef").unwrap();
                    let char = xml.descendants().find(|node| {
                        node.has_tag_name("charPr") && node.attribute("id") == Some(shape)
                    }).unwrap();
                    let height_attribute = char.attribute_node("height").unwrap();
                    assert_ne!(height_attribute.value(), height.as_str());
                    edits.push((height_attribute.range_value(), height.as_str()));
                }
                if shifted {
                    let border = resources.paragraph_border.to_string();
                    let fill = xml.descendants().find(|node| {
                        node.has_tag_name("borderFill") && node.attribute("id") == Some(border.as_str())
                    }).unwrap();
                    for side in ["leftBorder", "rightBorder", "topBorder", "bottomBorder"] {
                        let attribute = fill.children().find(|node| node.has_tag_name(side)).unwrap().attribute_node("type").unwrap();
                        assert_eq!(attribute.value(), "SOLID");
                        edits.push((attribute.range_value(), "DOT"));
                    }
                }
                edits.sort_unstable_by_key(|(range, _)| std::cmp::Reverse(range.start));
                for (range, value) in edits { header.replace_range(range, value); }
                header
            });
            (editor.open_document(&header).unwrap(), resources.character_shape)
        };
        let (source_template, source_shape) = author(false, None);
        let (target_template, target_shape) = author(true, None);
        let (resized_template, _) = author(false, Some(1773));
        assert_ne!(source_shape, target_shape);
        let choose_import = |path: &Path, cancel: bool| import_portable_style_via_menu(hwnd, path, !cancel);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let source_bytes = editor.encode_document(source_template, format).unwrap();
            let target_bytes = editor.encode_document(target_template, format).unwrap();
            let source = scratch.join(format!("portable-character-source.{ext}"));
            let target = scratch.join(format!("portable-character-target.{ext}"));
            std::fs::write(&source, &source_bytes).unwrap();
            std::fs::write(&target, &target_bytes).unwrap();
            state.open_document_path(hwnd, source.clone());
            let before = revision();
            let package = scratch.join(format!("portable-character-{ext}.json"));
            VIEW_BACKUP_REQUEST.set(Some((package.clone(), false)));
            choose_last_popup_entry(hwnd, MenuCommand::ExportPortableParagraphStyles, None);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
            let json = std::fs::read(&package).unwrap_or_else(|error| panic!("{ext}: {error}, {:?}", state.preview.borrow().notice()));
            let styles = jueony_editor_native::workspaces::read_portable_styles(&json).unwrap();
            assert_eq!(styles.len(), 1);
            assert_eq!((styles[0].name.as_str(), styles[0].style_type, styles[0].next_package_index), (NAME, 1, 0));
            assert!(jueony_editor_native::workspaces::read_portable_paragraph_styles(&json).is_err());
            let mut parsed: serde_json::Value = serde_json::from_slice(&json).unwrap();
            assert!(parsed["styles"][0]["para"].get("decoration").is_none());
            assert_eq!(parsed["styles"][0]["char"]["decoration"]["fillColor"], "#f8e6d0");
            assert_eq!(revision(), before);

            state.open_document_path(hwnd, target.clone());
            let baseline = editor.open_document(&target_bytes).unwrap();
            let layout = editor.page_layout(baseline, 0..1).unwrap();
            assert_eq!(editor.paragraph_solid_border(baseline, paragraph), Err(jueony_editor_native::DocumentError::Unsupported));
            let before = revision();
            let encode = || state.preview.borrow().serialize_for_page_approval_test(format);
            let unchanged = encode();
            parsed["styles"][0]["char"]["fontFamilies"][0] = serde_json::json!("존재하지 않는 합성 글꼴");
            let invalid = scratch.join(format!("portable-character-rejected-{ext}.json"));
            std::fs::write(&invalid, serde_json::to_vec(&parsed).unwrap()).unwrap();
            choose_import(&invalid, false);
            choose_import(&package, true);
            assert_eq!(revision(), before);
            assert_eq!(encode(), unchanged);
            choose_import(&package, false);
            assert_eq!(revision().revision, before.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(encode(), unchanged);
            send_command(hwnd, MenuCommand::Redo);
            let output = scratch.join(format!("portable-character-imported.{ext}"));
            FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            let saved = editor.open_file(output).unwrap();
            let original = editor.character_style_declarations(baseline).unwrap();
            let declared = editor.character_style_declarations(saved).unwrap();
            assert_eq!(&declared[..original.len()], original.as_slice());
            let [added] = &declared[original.len()..] else { panic!("expected one stored character style") };
            assert_eq!(added.1, format!("{NAME} (가져옴 1)"));
            let serialized = editor.encode_document(saved, DocumentFormat::Hwpx).unwrap();
            let header = portable_pair_xml(&serialized, "Contents/header.xml");
            let xml = roxmltree::Document::parse(&header).unwrap();
            let added_id = added.0.to_string();
            let declaration = xml.descendants().find(|node| {
                node.has_tag_name("style") && node.attribute("id") == Some(added_id.as_str())
            }).unwrap();
            assert_eq!(declaration.attribute("type"), Some("CHAR"));
            assert_eq!(declaration.attribute("paraPrIDRef"), Some("0"));
            assert_eq!(declaration.attribute("nextStyleIDRef"), Some("0"));
            assert_eq!(declaration.attribute("charPrIDRef").unwrap().parse::<u16>().unwrap(), target_shape);
            assert_eq!(editor.paragraph_style_declarations(saved), editor.paragraph_style_declarations(baseline));
            assert_eq!(editor.paragraph(saved, paragraph), editor.paragraph(baseline, paragraph));
            assert_eq!(editor.page_layout(saved, 0..1).unwrap(), layout);
            assert_eq!(std::fs::read(source).unwrap(), source_bytes);
            assert_eq!(std::fs::read(&target).unwrap(), target_bytes);

            let resized_bytes = editor.encode_document(resized_template, format).unwrap();
            let resized = editor.open_document(&resized_bytes).unwrap();
            let sized_package = scratch.join(format!("portable-character-size-{ext}.json"));
            editor.export_portable_styles(resized, id, &sized_package).unwrap();
            let sized_json = std::fs::read(&sized_package).unwrap();
            let mut sized: serde_json::Value = serde_json::from_slice(&sized_json).unwrap();
            let original: serde_json::Value = serde_json::from_slice(&json).unwrap();
            assert_eq!(sized["styles"][0]["char"]["fontSize"], 1773);
            sized["styles"][0]["char"]["fontSize"] = original["styles"][0]["char"]["fontSize"].clone();
            assert_eq!(sized, original);

            let baseline_hwpx = editor.encode_document(baseline, DocumentFormat::Hwpx).unwrap();
            let baseline_header = portable_pair_xml(&baseline_hwpx, "Contents/header.xml");
            let baseline_xml = roxmltree::Document::parse(&baseline_header).unwrap();
            let shapes: Vec<_> = baseline_xml.descendants().filter(|node| node.has_tag_name("charPr")).collect();
            assert!(shapes.iter().all(|shape| shape.attribute("height") != Some("1773")));
            let baseline_count = shapes.len();
            state.open_document_path(hwnd, target.clone());
            let before = revision();
            let raw_before = encode();
            let mut incompatible: serde_json::Value = serde_json::from_slice(&sized_json).unwrap();
            incompatible["styles"][0]["char"]["fontFamilies"][0] = serde_json::json!("크기와 함께 달라진 글꼴");
            let incompatible_path = scratch.join(format!("portable-character-size-incompatible-{ext}.json"));
            std::fs::write(&incompatible_path, serde_json::to_vec(&incompatible).unwrap()).unwrap();
            choose_import(&incompatible_path, false);
            assert_eq!(revision(), before);
            assert_eq!(encode(), raw_before);

            choose_import(&sized_package, false);
            assert_eq!(revision().revision, before.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(encode(), raw_before);
            send_command(hwnd, MenuCommand::Redo);
            let path = scratch.join(format!("portable-character-size-imported.{ext}"));
            FORM_SAVE_REQUEST.set(Some((path.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            let reopened = editor.open_file(path).unwrap();
            let readback = editor.encode_document(reopened, DocumentFormat::Hwpx).unwrap();
            let readback_header = portable_pair_xml(&readback, "Contents/header.xml");
            let xml = roxmltree::Document::parse(&readback_header).unwrap();
            let shapes: Vec<_> = xml.descendants().filter(|node| node.has_tag_name("charPr")).collect();
            assert_eq!(shapes.len(), baseline_count + 1);
            let new_id = baseline_count.to_string();
            assert_eq!(shapes[baseline_count].attribute("id"), Some(new_id.as_str()));
            assert_eq!(shapes[baseline_count].attribute("height"), Some("1773"));
            let imported_name = format!("{NAME} (가져옴 1)");
            let declaration = xml.descendants().find(|node| {
                node.has_tag_name("style") && node.attribute("name") == Some(imported_name.as_str())
            }).unwrap();
            assert_eq!(declaration.attribute("type"), Some("CHAR"));
            assert_eq!(declaration.attribute("paraPrIDRef"), Some("0"));
            assert_eq!(declaration.attribute("charPrIDRef"), Some(new_id.as_str()));
            assert_eq!(editor.page_layout(reopened, 0..1).unwrap(), layout);
            assert_eq!(std::fs::read(target).unwrap(), target_bytes);
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct PortablePairResources {
        tab: u16,
        paragraph_border: u16,
        character_border: u16,
        character_shape: u16,
    }

    fn author_portable_pair_with_tabs(
        editor: &mut jueony_editor_native::Jueony, canonical: &[u8], styles: &[u8],
        geometry: jueony_editor_native::ParagraphGeometry, shifted: bool,
    ) -> (jueony_editor_native::DocumentVersion, PortablePairResources) {
        use jueony_editor_native::{ParagraphTabStop, ParagraphTabs};

        let paragraph = Paragraph { section: 0, index: 0 };
        let mut version = editor.open_document(canonical).unwrap();
        if shifted {
            version = editor.set_paragraph_tabs(version, paragraph, ParagraphTabs {
                auto_left: false, auto_right: false,
                stops: vec![ParagraphTabStop { position: 1200, alignment: 0, leader: 0 }],
            }).unwrap();
            version = editor.set_paragraph_solid_background(version, paragraph, [5, 9, 19]).unwrap();
        }
        let tabs = ParagraphTabs {
            auto_left: true, auto_right: false,
            stops: vec![
                ParagraphTabStop { position: 3600, alignment: 1, leader: 2 },
                ParagraphTabStop { position: 7200, alignment: 3, leader: 3 },
            ],
        };
        version = editor.set_paragraph_tabs(version, paragraph, tabs.clone()).unwrap();
        version = editor.set_paragraph_geometry(version, paragraph, geometry).unwrap();
        version = editor.set_paragraph_solid_background(version, paragraph, [248, 230, 208]).unwrap();
        version = editor.set_paragraph_solid_border(version, paragraph, [145, 54, 26]).unwrap();
        let char_fixture = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let char_shape = editor.paragraph_style_shape_ids(version, styles[0]).unwrap().1;
        assert!(styles.iter().all(|&style| editor.paragraph_style_shape_ids(version, style).unwrap().1 == char_shape));
        let char_shape = char_shape.to_string();
        let char_border = {
            let shape = portable_pair_body_shape(&char_fixture);
            let header_xml = portable_pair_xml(&char_fixture, "Contents/header.xml");
            let header = roxmltree::Document::parse(&header_xml).unwrap();
            let para = header.descendants().find(|node| {
                node.has_tag_name("paraPr") && node.attribute("id") == Some(shape.as_str())
            }).unwrap();
            para.children().find(|node| node.has_tag_name("border"))
                .unwrap().attribute("borderFillIDRef").unwrap().to_owned()
        };

        version = editor.set_paragraph_solid_background(version, paragraph, PORTABLE_PAIR_BACKGROUND).unwrap();
        version = editor.set_paragraph_solid_border(version, paragraph, PORTABLE_PAIR_BORDER).unwrap();
        assert_eq!(editor.paragraph_tabs(version, paragraph), Ok(tabs));
        assert_eq!(editor.paragraph_geometry(version, paragraph), Ok(geometry));
        let shaped = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let para_id = portable_pair_body_shape(&shaped);
        let shaped = rewrite_style_header(&shaped, |mut header| {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let chars = xml.descendants().find(|node| {
                node.has_tag_name("charPr") && node.attribute("id") == Some(char_shape.as_str())
            }).unwrap();
            let list = chars.parent().unwrap();
            let count = list.attribute("itemCnt").unwrap().parse::<u16>().unwrap();
            let last = list.children().filter(|node| node.has_tag_name("charPr")).last().unwrap();
            assert_eq!(last.attribute("id").unwrap().parse::<u16>().unwrap() + 1, count);
            let next_char = count + u16::from(shifted);
            let next_id = next_char.to_string();
            let clone_char = |id: &str, border: &str| {
                let range = chars.range();
                let mut fragment = header[range.clone()].to_owned();
                let mut changes = [("id", id), ("borderFillIDRef", border)].map(|(name, value)| {
                    let span = chars.attribute_node(name).unwrap().range_value();
                    (span.start - range.start..span.end - range.start, value)
                });
                changes.sort_unstable_by_key(|(span, _)| std::cmp::Reverse(span.start));
                for (span, value) in changes {
                    fragment.replace_range(span, value);
                }
                fragment
            };
            let mut added = String::new();
            if shifted {
                added.push_str(&clone_char(&count.to_string(), chars.attribute("borderFillIDRef").unwrap()));
            }
            added.push_str(&clone_char(&next_id, &char_border));

            let mut edits = vec![
                (list.attribute_node("itemCnt").unwrap().range_value(), (next_char + 1).to_string()),
                (last.range().end..last.range().end, added),
            ];
            for &id in styles {
                let id = id.to_string();
                let style = xml.descendants().find(|node| node.has_tag_name("style") && node.attribute("id") == Some(id.as_str())).unwrap();
                edits.push((style.attribute_node("paraPrIDRef").unwrap().range_value(), para_id.clone()));
                edits.push((style.attribute_node("charPrIDRef").unwrap().range_value(), next_id.clone()));
            }
            edits.sort_unstable_by_key(|(range, _)| std::cmp::Reverse(range.start));
            for (range, value) in edits {
                header.replace_range(range, &value);
            }
            header
        });
        let document = editor.open_document(&shaped).unwrap();
        assert_eq!(editor.paragraph_geometry(document, paragraph), Ok(geometry));
        let shape = editor.paragraph_style_shape_ids(document, styles[0]).unwrap().0;
        let (saved_shape, resources) = portable_pair_saved_resources(&shaped, styles[0]);
        assert_eq!(editor.paragraph_style_shape_ids(document, styles[0]).unwrap().1, resources.character_shape);
        assert_eq!(shape, saved_shape);
        assert_ne!(resources.paragraph_border, resources.character_border);
        (document, resources)
    }

    fn author_portable_pair_outline(
        editor: &mut jueony_editor_native::Jueony, canonical: &[u8],
        style: u8, format: DocumentFormat, shifted: bool,
    ) -> (Vec<u8>, u16) {
        use jueony_editor_native::{BasicNumbering, BasicNumberingPattern};

        let paragraph = Paragraph { section: 0, index: 0 };
        let mut version = editor.open_document(canonical).unwrap();
        let shape = editor.paragraph_style_shape_ids(version, style).unwrap().0.to_string();
        if shifted {
            let (unrelated, _) = editor.create_basic_numbering(version, paragraph, BasicNumbering {
                pattern: BasicNumberingPattern::Decimal, level: 0, start: 17,
            }).unwrap();
            version = editor.set_paragraph_numbering(unrelated, paragraph, None).unwrap();
        }
        let (numbered, id) = editor.create_basic_numbering(version, paragraph, BasicNumbering {
            pattern: BasicNumberingPattern::Parenthesized, level: 6, start: 23,
        }).unwrap();
        let unnumbered = editor.set_paragraph_numbering(numbered, paragraph, None).unwrap();
        let fixture = editor.encode_document(unnumbered, DocumentFormat::Hwpx).unwrap();
        let wanted_id = id.to_string();
        let fixture = rewrite_style_header(&fixture, |mut header| {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let definition = xml.descendants().find(|node| {
                node.has_tag_name("numbering") && node.attribute("id") == Some(wanted_id.as_str())
            }).unwrap();
            let heads: Vec<_> = definition.children().filter(|node| node.has_tag_name("paraHead")).collect();
            assert_eq!(heads.len(), 10);
            let count = if format == DocumentFormat::Hwpx { 10 } else { 7 };
            let mut edits = Vec::new();
            for head in &heads[..count] {
                let marker = head.attribute_node("charPrIDRef").unwrap();
                assert_eq!(marker.value(), "0");
                edits.push((marker.range_value(), "4294967295"));
            }
            if count == 7 {
                // The HWP fixture must have a genuine seven-head record.
                // The HWP writer omits the extension when input heads 8–10 are absent.
                edits.push((heads[7].range().start..heads[9].range().end, ""));
            }
            let paragraph_shape = xml.descendants().find(|node| {
                node.has_tag_name("paraPr") && node.attribute("id") == Some(shape.as_str())
            }).unwrap();
            let headings: Vec<_> = paragraph_shape.descendants().filter(|node| node.has_tag_name("heading")).collect();
            assert!(!headings.is_empty());
            for heading in headings {
                let kind = heading.attribute_node("type").unwrap();
                let level = heading.attribute_node("level").unwrap();
                assert_eq!((kind.value(), heading.attribute("idRef"), level.value()), ("NONE", Some("0"), "0"));
                edits.push((kind.range_value(), "OUTLINE"));
                edits.push((level.range_value(), "6"));
            }
            edits.sort_unstable_by_key(|(range, _)| std::cmp::Reverse(range.start));
            for (range, value) in edits {
                header.replace_range(range, value);
            }
            header
        });
        let fixture = rewrite_style_xml(&fixture, "Contents/section0.xml", |mut section| {
            let xml = roxmltree::Document::parse(&section).unwrap();
            let mut owners = xml.descendants().filter(|node| node.has_tag_name("secPr"));
            let owner = owners.next().unwrap().attribute_node("outlineShapeIDRef").unwrap().range_value();
            assert!(owners.next().is_none());
            let body = xml.root_element().children().find(|node| node.has_tag_name("p")).unwrap();
            let body_shape = body.attribute_node("paraPrIDRef").unwrap().range_value();
            assert!(body_shape.end < owner.start);
            section.replace_range(owner, &wanted_id);
            section.replace_range(body_shape, &shape);
            section
        });
        let fixture = if format == DocumentFormat::Hwpx {
            fixture
        } else {
            let source = editor.open_document(&fixture).unwrap();
            editor.encode_document(source, format).unwrap()
        };
        (fixture, id)
    }

    fn portable_pair_xml(hwpx: &[u8], entry: &str) -> String {
        use std::io::Read;

        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(hwpx)).unwrap();
        let mut xml = String::new();
        zip.by_name(entry).unwrap().read_to_string(&mut xml).unwrap();
        xml
    }

    fn portable_pair_body_shape(hwpx: &[u8]) -> String {
        let section = portable_pair_xml(hwpx, "Contents/section0.xml");
        let xml = roxmltree::Document::parse(&section).unwrap();
        xml.root_element().children().find(|node| node.has_tag_name("p"))
            .unwrap().attribute("paraPrIDRef").unwrap().to_owned()
    }

    fn portable_pair_saved_resources(hwpx: &[u8], style: u8) -> (u16, PortablePairResources) {
        let header = portable_pair_xml(hwpx, "Contents/header.xml");
        let xml = roxmltree::Document::parse(&header).unwrap();
        let style_id = style.to_string();
        let style = xml.descendants().find(|node| {
            node.has_tag_name("style") && node.attribute("id") == Some(style_id.as_str())
        }).unwrap();
        let shape = style.attribute("paraPrIDRef").unwrap();
        let char_shape = style.attribute("charPrIDRef").unwrap();
        let para = xml.descendants().find(|node| {
            node.has_tag_name("paraPr") && node.attribute("id") == Some(shape)
        }).unwrap();
        let chars = xml.descendants().find(|node| {
            node.has_tag_name("charPr") && node.attribute("id") == Some(char_shape)
        }).unwrap();
        let tab = para.attribute("tabPrIDRef").unwrap();
        let border = para.children().find(|node| node.has_tag_name("border"))
            .unwrap().attribute("borderFillIDRef").unwrap();
        let char_border = chars.attribute("borderFillIDRef").unwrap();
        (shape.parse().unwrap(), PortablePairResources {
            tab: tab.parse().unwrap(), paragraph_border: border.parse().unwrap(),
            character_border: char_border.parse().unwrap(), character_shape: char_shape.parse().unwrap(),
        })
    }


    fn assert_portable_paragraph_pair_import(
        window: &Window, scratch: &Path, format: DocumentFormat, ext: &str,
        original: &Path, package: &Path, resources: PortablePairResources, geometry: jueony_editor_native::ParagraphGeometry,
        outline_id: u16,
    ) {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;

        let state = &window.state;
        let hwnd = window.hwnd;
        let original_bytes = std::fs::read(original).unwrap();
        let package_bytes = std::fs::read(package).unwrap();
        let mut reference = jueony_editor_native::open();
        let source = reference.open_document(&original_bytes).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let body = reference.paragraph(source, paragraph).unwrap();
        let owner = reference.paragraph_style(source, paragraph).unwrap();
        let outline = reference.paragraph_outline(source, paragraph).unwrap();
        assert_eq!((outline.level, outline.definition_id), (Some(6), outline_id), "{format:?}");
        assert_eq!(reference.paragraph_geometry(source, paragraph), Ok(geometry));
        let layout = reference.page_layout(source, 0..1).unwrap();
        let originals = reference.paragraph_style_declarations(source).unwrap();
        let number = originals.len() + reference.character_style_declarations(source).unwrap().len();
        let expected_ids = [u8::try_from(number).unwrap(), u8::try_from(number + 1).unwrap()];
        let expected_names = ["합성 휴대 문단 뒤 (가져옴 1)", "합성 휴대 문단 앞 (가져옴 1)"];
        let check = |native_bytes: &[u8]| {
            let mut editor = jueony_editor_native::open();
            let saved = editor.open_document(native_bytes).unwrap();
            let definitions = editor.paragraph_style_declarations(saved).unwrap();
            let hwpx = editor.encode_document(saved, DocumentFormat::Hwpx).unwrap();
            assert_eq!(&definitions[..originals.len()], originals.as_slice());
            assert_eq!(&definitions[originals.len()..],
                &[(expected_ids[0], expected_names[0].to_owned()), (expected_ids[1], expected_names[1].to_owned())]);
            for slot in [0, 1] {
                let style = expected_ids[slot];
                assert_eq!(editor.next_paragraph_style(saved, style), Ok(Some(expected_ids[1 - slot])));
                let (_, saved_resources) = portable_pair_saved_resources(&hwpx, style);
                assert_eq!(saved_resources, resources);
                let original_name = expected_names[slot].split(" (").next().unwrap();
                let original_style = originals.iter().find(|(_, name)| name == original_name).unwrap().0;
                assert_eq!(editor.paragraph_style_shape_ids(saved, style),
                    reference.paragraph_style_shape_ids(source, original_style));
                assert_eq!(editor.next_paragraph_style(saved, original_style),
                    reference.next_paragraph_style(source, original_style));
            }
            assert_eq!(editor.paragraph(saved, paragraph), Ok(body));
            assert_eq!(editor.paragraph_style(saved, paragraph), Ok(owner));
            assert_eq!(editor.paragraph_outline(saved, paragraph), Ok(outline));
            assert_eq!(editor.paragraph_geometry(saved, paragraph), Ok(geometry));
            assert_eq!(editor.paragraph_solid_border(saved, paragraph), Ok(Some(PORTABLE_PAIR_BORDER)));
            assert_eq!(editor.paragraph_solid_background(saved, paragraph), Ok(Some(PORTABLE_PAIR_BACKGROUND)));
            assert_eq!(editor.page_layout(saved, 0..1).unwrap(), layout);
        };
        let revision = || state.preview.borrow().page_with_version().unwrap().0;
        let encode = || state.preview.borrow().serialize_for_page_approval_test(format);
        let choose = |path: &Path, cancel: bool| import_portable_style_via_menu(hwnd, path, !cancel);

        let before = revision();
        let unchanged = encode();
        choose(package, true);
        assert_eq!(revision(), before);
        assert_eq!(encode(), unchanged);

        let mut invalid: serde_json::Value = serde_json::from_slice(&package_bytes).unwrap();
        invalid["styles"][1]["char"]["fontFamilies"][0] = serde_json::json!("검증용 일치하지 않는 글꼴");
        let invalid = serde_json::to_vec(&invalid).unwrap();
        let mismatch = scratch.join(format!("portable-second-unmatched-{ext}.json"));
        std::fs::write(&mismatch, &invalid).unwrap();
        choose(&mismatch, false);
        assert_eq!(revision(), before, "{:?}", state.preview.borrow().notice());
        assert_eq!(encode(), unchanged);
        send_command(hwnd, MenuCommand::Undo);
        assert_eq!(revision(), before);

        let mut different_outline: serde_json::Value = serde_json::from_slice(&package_bytes).unwrap();
        different_outline["styles"][1]["para"]["outline"]["definition"]["levels"][6]["start"] = serde_json::json!(24);
        let different_outline = serde_json::to_vec(&different_outline).unwrap();
        assert!(jueony_editor_native::workspaces::read_portable_paragraph_pair(&different_outline).is_ok());
        let incompatible = scratch.join(format!("portable-outline-unmatched-{ext}.json"));
        std::fs::write(&incompatible, different_outline).unwrap();
        choose(&incompatible, false);
        assert_eq!(revision(), before, "{:?}", state.preview.borrow().notice());
        assert_eq!(encode(), unchanged);

        choose(package, false);
        assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
        check(&encode());
        send_command(hwnd, MenuCommand::Undo);
        let undone = revision();
        assert_eq!(encode(), unchanged);
        send_command(hwnd, MenuCommand::Undo);
        assert_eq!(revision(), undone);
        send_command(hwnd, MenuCommand::Redo);
        assert_eq!(revision().revision, undone.revision + 1);
        check(&encode());

        let copy = scratch.join(format!("portable-pair-imported.{ext}"));
        FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
        send_command(hwnd, MenuCommand::SaveAs);
        assert!(FORM_SAVE_REQUEST.take().is_none());
        check(&std::fs::read(copy).unwrap());
        assert_eq!(std::fs::read(original).unwrap(), original_bytes);
        assert_eq!(std::fs::read(package).unwrap(), package_bytes);
        assert_eq!(std::fs::read(mismatch).unwrap(), invalid);
    }


    fn assert_custom_hwpx_paragraph_style_copy(window: &Window, scratch: &Path) {
        use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;

        const MARGIN: i32 = 4320;
        const PRIVATE_BODY: &str = "사본에 들어가지 않을 문장";
        const TARGET_BODY: &str = "서식을 적용할 문장";
        const EXPORTED: &str = "사용자 왼쪽 여백";
        const IMPORTED: &str = "가져온 사용자 왼쪽 여백";
        let hwnd = window.hwnd;
        let state = &window.state;
        let mut editor = jueony_editor_native::open();
        let format = DocumentFormat::Hwpx;
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let styles = editor.paragraph_style_declarations(blank).unwrap();
        let (index, (style, _)) = styles.iter().enumerate().find(|(_, (_, name))| name == "본문").unwrap();
        assert!(index < 9);
        let key = b'1' + index as u8;
        let (shape, _) = editor.paragraph_style_shape_ids(blank, *style).unwrap();
        let target = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: TARGET_BODY,
        }).unwrap();
        let original_geometry = editor.paragraph_geometry(target, paragraph).unwrap();
        assert_ne!(original_geometry.margin_left, MARGIN);
        let target_path = scratch.join("custom-shape-target.hwpx");
        let target_bytes = editor.encode_document(target, format).unwrap();
        std::fs::write(&target_path, &target_bytes).unwrap();
        let source = editor.replace_text(ReplaceText {
            version: target, range: TextRange { paragraph, bytes: 0..TARGET_BODY.len() }, replacement: PRIVATE_BODY,
        }).unwrap();
        let source = editor.set_paragraph_style(source, paragraph, *style).unwrap();
        let source_bytes = rewrite_style_header(&editor.encode_document(source, format).unwrap(), |mut header| {
            let xml = roxmltree::Document::parse(&header).unwrap();
            let wanted = shape.to_string();
            let owner = xml.descendants().find(|node| {
                node.has_tag_name("paraPr") && node.attribute("id") == Some(wanted.as_str())
            }).unwrap();
            let mut left_margins: Vec<_> = owner.descendants().filter(|node| node.has_tag_name("left")
                && node.parent().is_some_and(|parent| parent.has_tag_name("margin")))
                .map(|node| {
                    assert_eq!(node.attribute("unit"), Some("HWPUNIT"));
                    let half = node.ancestors().any(|ancestor| ancestor.has_tag_name("case"));
                    (node.attribute_node("value").unwrap().range_value(), if half { MARGIN / 2 } else { MARGIN })
                }).collect();
            assert!(!left_margins.is_empty());
            left_margins.sort_unstable_by_key(|(range, _)| range.start);
            for (range, value) in left_margins.into_iter().rev() {
                header.replace_range(range, &value.to_string());
            }
            header
        });
        let source_path = scratch.join("custom-shape-source.hwpx");
        std::fs::write(&source_path, &source_bytes).unwrap();
        let authored = editor.open_file(source_path.clone()).unwrap();
        let geometry = editor.paragraph_geometry(authored, paragraph).unwrap();
        assert_eq!(geometry.margin_left, MARGIN);
        state.open_document_path(hwnd, source_path.clone());
        let revision = || state.preview.borrow().page_with_version().unwrap().0;
        let before = revision();
        let copy = scratch.join("custom-shape-copy.hwpx");
        FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
        drive_style_dialogs(hwnd, MenuCommand::ExportParagraphStyle, StyleDialogAnswers {
            path: None, name: Some(EXPORTED), name_title: EXPORT_NAME_TITLE, popup_key: Some(key), step: 1,
        }, 3);
        assert!(FORM_SAVE_REQUEST.take().is_none());
        assert_eq!(revision(), before);
        assert!(copy.is_file(), "custom export: {:?}", state.preview.borrow().notice());
        let copied = editor.open_file(copy.clone()).unwrap();
        assert_eq!(editor.paragraph(copied, paragraph), Ok(""));
        let rows = u8::try_from(editor.character_style_declarations(copied).unwrap().len() + 1).unwrap();

        state.open_document_path(hwnd, target_path.clone());
        let before = revision();
        STYLE_ORDER_ROWS_FROM_END.set(rows);
        drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
            path: Some(copy.to_str().unwrap().to_owned()), name: Some(IMPORTED), name_title: IMPORT_NAME_TITLE, popup_key: None, step: 0,
        }, 3);
        assert_eq!(STYLE_DIALOG_INITIAL.take(), EXPORTED);
        assert_eq!(revision().revision, before.revision + 1, "custom import: {:?}", state.preview.borrow().notice());
        shortcut(state, hwnd, VK_RIGHT.0, false, true);
        let seen = choose_in_style_dialog(hwnd, StylePick::Last, None);
        assert_eq!(seen.rows.last().map(String::as_str), Some(IMPORTED));
        assert_eq!(revision().revision, before.revision + 2);
        let saved = scratch.join("custom-shape-applied.hwpx");
        state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
        let reopened = editor.open_file(saved).unwrap();
        assert_eq!(editor.paragraph(reopened, paragraph), Ok(TARGET_BODY));
        assert_eq!(editor.paragraph_geometry(reopened, paragraph), Ok(geometry));
        let selected = editor.paragraph_style(reopened, paragraph).unwrap();
        assert!(editor.paragraph_style_declarations(reopened).unwrap().contains(&(selected, IMPORTED.to_owned())));
        assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
        assert_eq!(std::fs::read(target_path).unwrap(), target_bytes);
    }

    #[test]
    fn n011_linked_paragraph_style_copy_win32_roundtrip_both_formats() {
        // Run this exact in the central synthetic HWND child with a process timeout.
        on_test_desktop("N011LinkedStyleCopy", |_| {
            use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;

            const SOURCE_NAME: &str = "합성 연결 A";
            const COPY_NAME: &str = "연결 A 사본";
            const IMPORT_NAME: &str = "가져온 연결 A";
            const TARGET_TEXT: &str = "대상 본문 📝";
            // The empty HWPX template already contains this terminal style.
            const B: u8 = 0;

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let blank = editor.create_document().unwrap();
            let blank_catalog = editor.paragraph_style_declarations(blank).unwrap();
            let b_name = &blank_catalog.iter().find(|(id, _)| *id == B).unwrap().1;
            assert_eq!(editor.next_paragraph_style(blank, B), Ok(Some(B)));
            let other = blank_catalog.iter().find(|(_, name)| name == "본문").unwrap().0;
            let target = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: TARGET_TEXT,
            }).unwrap();
            let target_hwpx = editor.encode_document(target, DocumentFormat::Hwpx).unwrap();
            let mismatching_hwpx = rewrite_style_header(&target_hwpx, |mut header| {
                let xml = roxmltree::Document::parse(&header).unwrap();
                let other = other.to_string();
                let reference = |id: &str| xml.descendants()
                    .find(|node| node.has_tag_name("style") && node.attribute("id") == Some(id))
                    .unwrap().attribute_node("paraPrIDRef").unwrap();
                let b = B.to_string();
                let original = reference(&b);
                let replacement = reference(&other).value().to_owned();
                assert_ne!(original.value(), replacement, "B must have a different stored paragraph shape");
                let range = original.range_value();
                header.replace_range(range, &replacement);
                header
            });

            for (source_format, source_ext) in formats {
                let source = editor.create_document().unwrap();
                let source = editor.replace_text(ReplaceText {
                    version: source, range: TextRange { paragraph, bytes: 0..0 }, replacement: "사본에 포함하지 않을 원본 본문",
                }).unwrap();
                let (source, a) = editor.create_paragraph_style(source, B, SOURCE_NAME).unwrap();
                let source = editor.set_next_paragraph_style(source, a, B).unwrap();
                let source_path = scratch.path().join(format!("source.{source_ext}"));
                let source_bytes = editor.encode_document(source, source_format).unwrap();
                std::fs::write(&source_path, &source_bytes).unwrap();
                let source = editor.open_file(source_path.clone()).unwrap();
                assert_eq!(editor.next_paragraph_style(source, a), Ok(Some(B)));
                assert_eq!(editor.next_paragraph_style(source, B), Ok(Some(B)));
                assert_eq!(editor.paragraph_style_declarations(source).unwrap().last()
                    .map(|(id, name)| (*id, name.as_str())), Some((a, SOURCE_NAME)));
                state.open_document_path(hwnd, source_path.clone());
                let before_export = revision();
                let copy_path = scratch.path().join(format!("copy-{source_ext}.hwpx"));
                FORM_SAVE_REQUEST.set(Some((copy_path.clone(), false)));
                STYLE_ORDER_ROWS_FROM_END.set(rows_for_last_paragraph_style(&editor, source));
                drive_style_dialogs(hwnd, MenuCommand::ExportParagraphStyle, StyleDialogAnswers {
                    path: None, name: Some(COPY_NAME), name_title: EXPORT_NAME_TITLE, popup_key: None, step: 1,
                }, 3);
                assert!(FORM_SAVE_REQUEST.take().is_none(), "native save dialog was opened");
                assert_eq!(STYLE_DIALOG_INITIAL.take(), format!("{SOURCE_NAME} 사본"));
                assert_eq!(state.preview.borrow().notice(), Some("문단 스타일 사본을 저장했습니다."));
                assert_eq!(state.preview.borrow().file_path(), Some(source_path.as_path()));
                assert_eq!(revision(), before_export);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), before_export);

                let copy_bytes = std::fs::read(&copy_path).unwrap();
                let copy = editor.open_file(copy_path.clone()).unwrap();
                let copy_catalog = editor.paragraph_style_declarations(copy).unwrap();
                let (copy_a, copy_name) = copy_catalog.last().unwrap();
                assert_eq!(copy_name, COPY_NAME);
                assert_eq!(&copy_catalog[..copy_catalog.len() - 1], blank_catalog.as_slice());
                assert_eq!(editor.paragraph(copy, paragraph), Ok(""));
                assert_ne!(*copy_a, B);
                assert_eq!(editor.next_paragraph_style(copy, *copy_a), Ok(Some(B)));
                assert_eq!(editor.next_paragraph_style(copy, B), Ok(Some(B)));

                for (target_format, target_ext) in formats {
                    for same in [true, false] {
                        if !same && target_format == DocumentFormat::Hwp {
                            continue; // The negative fixture changes only the HWPX style declaration.
                        }
                        let target_bytes = if same {
                            editor.encode_document(target, target_format).unwrap()
                        } else {
                            mismatching_hwpx.clone()
                        };
                        let stem = format!("{source_ext}-{target_ext}-{same}");
                        let target_path = scratch.path().join(format!("target-{stem}.{target_ext}"));
                        std::fs::write(&target_path, &target_bytes).unwrap();
                        let original = editor.open_file(target_path.clone()).unwrap();
                        let original_canonical = editor.encode_document(original, target_format).unwrap();
                        let original_catalog = editor.paragraph_style_declarations(original).unwrap();
                        assert!(original_catalog.iter().any(|(id, name)| *id == B && name == b_name));
                        assert_eq!(editor.next_paragraph_style(original, B), Ok(Some(B)));
                        let original_body_style = editor.paragraph_style(original, paragraph).unwrap();
                        let original_geometry = editor.paragraph_geometry(original, paragraph).unwrap();

                        state.open_document_path(hwnd, target_path.clone());
                        let before_import = revision();
                        STYLE_ORDER_ROWS_FROM_END.set(rows_for_last_paragraph_style(&editor, copy));
                        drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
                            path: Some(copy_path.to_str().unwrap().to_owned()), name: Some(IMPORT_NAME),
                            name_title: IMPORT_NAME_TITLE, popup_key: None, step: 0,
                        }, 3);
                        assert_eq!(STYLE_DIALOG_INITIAL.take(), COPY_NAME);
                        assert_eq!(revision().revision, before_import.revision + u64::from(same),
                            "{stem}: {:?}", state.preview.borrow().notice());
                        if !same {
                            assert!(state.preview.borrow().notice().unwrap().contains("리소스"));
                        }

                        let verify = |label: &str, imported: bool| {
                            let path = scratch.path().join(format!("{label}-{stem}.{target_ext}"));
                            state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                            let mut readback = jueony_editor_native::open();
                            let reopened = readback.open_file(path).unwrap();
                            let catalog = readback.paragraph_style_declarations(reopened).unwrap();
                            if imported {
                                let (id, name) = catalog.last().unwrap();
                                assert_eq!(name, IMPORT_NAME);
                                assert_ne!(*id, B);
                                assert_eq!(readback.next_paragraph_style(reopened, *id), Ok(Some(B)));
                                assert_eq!(&catalog[..catalog.len() - 1], original_catalog.as_slice());
                            } else {
                                assert_eq!(catalog, original_catalog);
                                let canonical = readback.encode_document(reopened, target_format).unwrap();
                                assert!(canonical == original_canonical, "{stem} {label}: canonical bytes changed");
                            }
                            assert_eq!(readback.next_paragraph_style(reopened, B), Ok(Some(B)));
                            assert_eq!(readback.paragraph(reopened, paragraph), Ok(TARGET_TEXT));
                            assert_eq!(readback.paragraph_style(reopened, paragraph), Ok(original_body_style));
                            assert_eq!(readback.paragraph_geometry(reopened, paragraph), Ok(original_geometry));
                        };
                        verify("after", same);
                        send_command(hwnd, MenuCommand::Undo);
                        assert_eq!(revision().revision, before_import.revision + if same { 2 } else { 0 },
                            "{stem}: first Undo revision");
                        verify("undo", false);
                        let undone = revision();
                        send_command(hwnd, MenuCommand::Undo);
                        assert_eq!(revision(), undone);
                        if same {
                            send_command(hwnd, MenuCommand::Redo);
                            verify("redo", true);
                        }
                        assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes);
                    }
                }

                assert_eq!(std::fs::read(&copy_path).unwrap(), copy_bytes);
                assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
            }
        });
    }

    fn rewrite_font_declarations(bytes: &[u8], conflicting: bool) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

        let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            let options = SimpleFileOptions::default().compression_method(entry.compression());
            output.start_file(entry.name(), options).unwrap();
            if entry.name() == "Contents/header.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let tree = roxmltree::Document::parse(&xml).unwrap();
                let mut edits = Vec::new();
                if conflicting {
                    // N011 declares a face the target lacks under a new ID, so a
                    // renamed face no longer refuses an import. Keep each name and
                    // change its stored weight instead: a target face with the same
                    // name and a different record can be neither reused nor declared.
                    for info in tree.descendants().filter(|node| node.has_tag_name(("http://www.hancom.co.kr/hwpml/2011/head", "typeInfo"))) {
                        let weight = info.attribute_node("weight").unwrap();
                        let changed = if weight.value() == "9" { "8" } else { "9" };
                        edits.push((weight.range_value(), changed.to_owned()));
                    }
                } else {
                    for group in tree.descendants().filter(|node| node.tag_name().name() == "fontface") {
                        let mut fonts = group.children().filter(|node| node.tag_name().name() == "font");
                        let first = fonts.next().unwrap();
                        let second = fonts.next().unwrap();
                        assert_eq!((first.attribute("id"), second.attribute("id")), (Some("0"), Some("1")));
                        let reordered = format!("{}{}", xml[second.range()].replacen("id=\"1\"", "id=\"0\"", 1),
                            xml[first.range()].replacen("id=\"0\"", "id=\"1\"", 1));
                        edits.push((first.range().start..second.range().end, reordered));
                    }
                    for font in tree.descendants().filter(|node| node.tag_name().name() == "fontRef") {
                        for attr in font.attributes() {
                            if let Some(replacement) = match attr.value() {
                                "0" => Some("1"),
                                "1" => Some("0"),
                                _ => None,
                            } {
                                edits.push((attr.range_value(), replacement.to_owned()));
                            }
                        }
                    }
                }
                assert!(!edits.is_empty());
                edits.sort_unstable_by_key(|(range, _)| range.start);
                for (range, value) in edits.into_iter().rev() {
                    xml.replace_range(range, &value);
                }
                output.write_all(xml.as_bytes()).unwrap();
            } else {
                std::io::copy(&mut entry, &mut output).unwrap();
            }
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn n011_hwp_next_style_import_win32_roundtrip_and_reject() {
        on_test_desktop("N011ImportNextStyle", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let source = editor.create_document().unwrap();
            let (row, (a, _)) = editor.paragraph_style_declarations(source).unwrap().into_iter()
                .enumerate().find(|(_, (_, name))| name == "본문").unwrap();
            assert!(row < 9);
            let (source, b) = editor.create_paragraph_style(source, 0, "합성 다음 B").unwrap();
            let source = editor.set_next_paragraph_style(source, a, b).unwrap();
            let bytes = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
            let input = scratch.path().join("source.hwp");
            std::fs::write(&input, &bytes).unwrap();

            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for same in [false, true] {
                    let target = editor.create_document().unwrap();
                    let (target, _) = editor.create_paragraph_style(target, 0, "합성 대상 자리").unwrap();
                    let from = if same { 0 } else {
                        editor.paragraph_style_declarations(target).unwrap().into_iter()
                            .find(|(_, name)| name == "본문").unwrap().0
                    };
                    let (target, mapped) = editor.create_paragraph_style(target, from, "합성 다음 B").unwrap();
                    assert_ne!(mapped, b);
                    let target = editor.set_paragraph_style(target, paragraph, mapped).unwrap();
                    let initial_catalog = editor.paragraph_style_declarations(target).unwrap();
                    let target_path = scratch.path().join(format!("target-{same}.{ext}"));
                    let target_bytes = editor.encode_document(target, format).unwrap();
                    std::fs::write(&target_path, &target_bytes).unwrap();
                    state.open_document_path(hwnd, target_path.clone());
                    let revision = || state.preview.borrow().page_with_version().unwrap().0.revision;
                    let before = revision();
                    if same {
                        // The first syllable of the existing "합성 대상 자리" is decomposed.
                        drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
                            path: Some(input.to_str().unwrap().to_owned()),
                            name: Some("\u{1112}\u{1161}\u{11b8}성 대상 자리"),
                            name_title: IMPORT_NAME_TITLE, popup_key: Some(b'1' + row as u8), step: 0,
                        }, 3);
                        assert_eq!(revision(), before, "{ext}: NFC-equivalent import must not edit");
                        assert_eq!(
                            state.preview.borrow().notice(),
                            Some("스타일 이름과 중복 여부를 확인하세요."),
                        );
                        assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes);
                    }
                    drive_style_dialogs(hwnd, MenuCommand::ParagraphStyleImport, StyleDialogAnswers {
                        path: Some(input.to_str().unwrap().to_owned()), name: Some("가져온 A"),
                        name_title: IMPORT_NAME_TITLE, popup_key: Some(b'1' + row as u8), step: 0,
                    }, 3);
                    assert_eq!(revision(), before + u64::from(same), "{ext} {same}: {:?}", state.preview.borrow().notice());
                    if !same {
                        assert!(state.preview.borrow().notice().unwrap().contains("리소스"));
                    }
                    let check = |label: &str, imported: bool| {
                        let path = scratch.path().join(format!("{label}-{same}.{ext}"));
                        state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                        let mut readback = jueony_editor_native::open();
                        let reopened = readback.open_file(path).unwrap();
                        let mut expected = initial_catalog.clone();
                        if imported {
                            let added = mapped.checked_add(1).unwrap();
                            expected.push((added, "가져온 A".into()));
                            assert_eq!(readback.next_paragraph_style(reopened, added), Ok(Some(mapped)));
                        }
                        assert_eq!(readback.paragraph_style_declarations(reopened).unwrap(), expected);
                        assert_eq!(readback.paragraph_style(reopened, paragraph), Ok(mapped));
                        assert_eq!(readback.next_paragraph_style(reopened, mapped), Ok(Some(mapped)));
                    };
                    check("after", same);
                    send_command(hwnd, MenuCommand::Undo);
                    check("undo", false);
                    let undone = revision();
                    send_command(hwnd, MenuCommand::Undo);
                    assert_eq!(revision(), undone);
                    assert_eq!(std::fs::read(target_path).unwrap(), target_bytes);
                }
            }
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        });
    }

    #[test]
    fn import_body_style_menu_preserves_source_and_target_history() {
        on_test_desktop("ImportBodyStyle", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let text = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
            }).unwrap();
            let target = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
            let target = editor.set_body_underline(target, TextRange { paragraph, bytes: 6..10 }, true).unwrap();
            let original = editor.paragraph_style(target, paragraph).unwrap();
            let catalog = editor.paragraph_style_declarations(target).unwrap();
            let source_version = editor.create_document().unwrap();
            let source_version = editor.replace_text(ReplaceText {
                version: source_version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "원본",
            }).unwrap();
            let source_hwpx = editor.encode_document(source_version, DocumentFormat::Hwpx).unwrap();
            let swapped = editor.open_document(&rewrite_font_declarations(&source_hwpx, false)).unwrap();
            let conflicting = editor.open_document(&rewrite_font_declarations(&source_hwpx, true)).unwrap();
            let target = editor.open_document(&editor.encode_document(target, DocumentFormat::Hwpx).unwrap()).unwrap();
            assert_ne!(
                editor.body_font_ids_at(swapped, TextPosition { paragraph, byte: 0 }).unwrap(),
                editor.body_font_ids_at(source_version, TextPosition { paragraph, byte: 0 }).unwrap(),
            );
            for (source_ext, source_format, extension, format) in [
                ("hwp", DocumentFormat::Hwp, "hwp", DocumentFormat::Hwp),
                ("hwpx", DocumentFormat::Hwpx, "hwpx", DocumentFormat::Hwpx),
                ("hwp", DocumentFormat::Hwp, "hwpx", DocumentFormat::Hwpx),
                ("hwpx", DocumentFormat::Hwpx, "hwp", DocumentFormat::Hwp),
            ] {
                let bytes = editor.encode_document(swapped, source_format).unwrap();
                let absent_bytes = editor.encode_document(conflicting, source_format).unwrap();
                let source = scratch.path().join(format!("원본-{extension}.{source_ext}"));
                let absent = scratch.path().join(format!("누락-{extension}.{source_ext}"));
                let target_path = scratch.path().join(format!("대상-{source_ext}.{extension}"));
                std::fs::write(&source, &bytes).unwrap();
                std::fs::write(&absent, &absent_bytes).unwrap();
                let target_bytes = editor.encode_document(target, format).unwrap();
                let initial_target = editor.open_document(&target_bytes).unwrap();
                let at_emoji = TextPosition { paragraph, byte: 6 };
                let target_fonts = editor.body_font_ids_at(initial_target, at_emoji).unwrap();
                std::fs::write(&target_path, target_bytes).unwrap();
                state.open_document_path(hwnd, target_path);
                for _ in 0..3 {
                    shortcut(state, hwnd, VK_RIGHT.0, false, false);
                }
                shortcut(state, hwnd, VK_LEFT.0, false, true);
                let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
                let selected = selection();
                assert_eq!((selected.start, selected.end), (2, 4));
                let revision = || state.preview.borrow().page_with_version().unwrap().0;
                let before = revision();
                import_via_menu(hwnd, None, None, 1);
                assert_eq!(revision(), before);
                assert_eq!(selection(), selected);
                import_via_menu(hwnd, Some(&source), None, 3);
                assert_eq!(revision(), before);
                let missing = scratch.path().join(format!("missing.{extension}"));
                import_via_menu(hwnd, Some(&missing), None, 1);
                assert_eq!(revision(), before);
                assert!(state.preview.borrow().notice().unwrap().contains("원본 파일"));
                let wrong_extension = if source_ext == "hwp" { "hwpx" } else { "hwp" };
                let mismatched = scratch.path().join(format!("mismatched-{source_ext}.{wrong_extension}"));
                std::fs::write(&mismatched, &bytes).unwrap();
                import_via_menu(hwnd, Some(&mismatched), None, 1);
                assert_eq!(revision(), before);
                assert_eq!(selection(), selected);
                assert_eq!(state.preview.borrow().notice(), Some("원본 파일의 확장자와 실제 문서 형식이 다릅니다."));
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), before);
                assert_eq!(std::fs::read(mismatched).unwrap(), bytes);
                const NAME: &str = "외부 스타일";
                // The replacement is a valid, compatible document with different bytes.
                let replacement = editor.encode_document(source_version, source_format).unwrap();
                assert_ne!(replacement, bytes);
                IMPORT_SOURCE_CHANGE.replace(Some((source.clone(), replacement.clone())));
                import_via_menu(hwnd, Some(&source), Some(NAME), 3);
                assert!(IMPORT_SOURCE_CHANGE.take().is_none());
                assert_eq!(revision(), before);
                assert_eq!(selection(), selected);
                assert!(state.preview.borrow().notice().unwrap().contains("원본 파일이 변경"));
                assert_eq!(std::fs::read(&source).unwrap(), replacement);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), before, "stale source must not add an Undo entry");
                std::fs::write(&source, &bytes).unwrap();
                println!("{source_ext} → {extension}: changed source rejected before import");
                // Same face names as the target with different stored records.
                import_via_menu(hwnd, Some(&absent), Some(NAME), 3);
                assert_eq!(revision(), before);
                assert!(state.preview.borrow().notice().unwrap().contains("리소스"));
                IMPORT_WRITABLE_SOURCE.replace(Some(source.clone()));
                import_via_menu(hwnd, Some(&source), Some(NAME), 3);
                assert!(IMPORT_WRITABLE_SOURCE.take().is_none());
                assert_eq!(revision(), before);
                assert_eq!(selection(), selected);
                assert_eq!(state.preview.borrow().notice(),
                    Some("선택한 원본 파일을 잠글 수 없습니다. 파일 사용을 마친 뒤 다시 시도하세요."));
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), before, "an open source writer must not add an Undo entry");
                drop(IMPORT_WRITER.take().expect("source writer must span the import"));
                import_via_menu(hwnd, Some(&source), Some(NAME), 3);
                let after = revision();
                assert_eq!(after.revision, before.revision + 1,
                    "{source_ext} → {extension}: {:?}", state.preview.borrow().notice());
                assert_eq!(selection(), selected);
                import_via_menu(hwnd, Some(&source), Some(NAME), 3);
                assert_eq!(revision(), after);
                assert!(state.preview.borrow().notice().unwrap().contains("중복"));
                let verify = |editor: &mut jueony_editor_native::Jueony, label: &str, imported| {
                    let saved = scratch.path().join(format!("{label}-{source_ext}.{extension}"));
                    state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                    let reopened = editor.open_file(saved).unwrap();
                    let declarations = editor.paragraph_style_declarations(reopened).unwrap();
                    assert_eq!(&declarations[..catalog.len()], catalog.as_slice());
                    assert_eq!(declarations.len(), catalog.len() + usize::from(imported));
                    assert_eq!(declarations.iter().any(|(_, name)| name == NAME), imported);
                    assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(original));
                    assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
                    assert_eq!(editor.paragraph_alignment(reopened, paragraph), Ok(ParagraphAlignment::Center));
                    assert_eq!(editor.body_underline_at(reopened, at_emoji), Ok(BodyUnderline::Single));
                    assert_eq!(editor.body_font_ids_at(reopened, at_emoji), Ok(target_fonts));
                };
                verify(&mut editor, "after-import", true);
                send_command(hwnd, MenuCommand::Undo);
                verify(&mut editor, "undone", false);
                send_command(hwnd, MenuCommand::Redo);
                verify(&mut editor, "redone", true);
                assert!(std::fs::read(&source).unwrap() == bytes);
                assert!(std::fs::read(&absent).unwrap() == absent_bytes);
                println!("{source_ext} -> {extension}: import, cancellation, rejection, Undo/Redo and reopen passed");
            }
        });
    }

    #[test]
    fn body_style_creation_and_dialog_application_have_separate_history() {
        on_test_desktop("BodyStyleCreate", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { section: 0, index: 1 };
            let at = |byte| TextPosition { paragraph: first, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞한📝끝",
            }).unwrap();
            let version = editor.split_paragraph(text, at("앞한📝끝".len())).unwrap().version;
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "다른 문단",
            }).unwrap();
            let catalog = editor.paragraph_style_declarations(version).unwrap();
            let source = editor.paragraph_style(version, first).unwrap();
            let neighbor = catalog.iter().find(|(id, name)| *id != source && name == "본문").unwrap().0;
            let version = editor.set_paragraph_style(version, second, neighbor).unwrap();
            let version = editor.set_paragraph_alignment(version, second, ParagraphAlignment::Right).unwrap();
            let version = editor.set_paragraph_alignment(version, first, ParagraphAlignment::Center).unwrap();
            let version = editor.set_body_underline(version, TextRange { paragraph: first, bytes: 6..10 }, true).unwrap();
            let second_start = TextPosition { paragraph: second, byte: 0 };
            let second_fonts = editor.body_font_ids_at(version, second_start).unwrap();
            let input = scratch.path().join("source.hwp");
            std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
            state.open_document_path(hwnd, input);
            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            let create = |name| answer_single_line_dialog(
                &window, MenuCommand::ParagraphStyleCreate, "새 문단 스타일", name,
            );
            assert_eq!(MenuCommand::ParagraphStyleCreate as u16, 1515);
            create(None);
            assert_eq!(revision(), before);
            create(Some(" 잘못된 이름"));
            assert_eq!(revision(), before);
            assert!(state.preview.borrow().notice().unwrap().contains("중복"));
            const NAME: &str = "검증용 문단 📝";
            create(Some(NAME));
            assert_eq!(revision().revision, before.revision + 1);
            assert_eq!(selection(), selected);
            let capture = state.preview.borrow().capture_body_style_selection().unwrap();
            assert_eq!(capture.current, source);
            let created = capture.declarations.iter().find(|(_, name)| name == NAME).unwrap().0;
            let after = revision();
            create(Some(NAME));
            assert_eq!(revision(), after);
            assert_eq!(selection(), selected);

            let expected = capture.declarations;
            assert_eq!(expected.last(), Some(&(created, NAME.into())));
            assert_eq!(&expected[..expected.len() - 1], catalog.as_slice());
            let verify_files = |editor: &mut jueony_editor_native::Jueony, label: &str, styles: &[_], second_style| {
                for extension in ["hwp", "hwpx"] {
                    let output = scratch.path().join(format!("{label}.{extension}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let reopened = editor.open_file(output).unwrap();
                    assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), styles);
                    assert_eq!(editor.paragraph_style(reopened, first), Ok(source));
                    assert_eq!(editor.paragraph_style(reopened, second), Ok(second_style));
                    assert_eq!(editor.paragraph(reopened, first), Ok("앞한📝끝"));
                    assert_eq!(editor.paragraph(reopened, second), Ok("다른 문단"));
                    assert_eq!(editor.paragraph_alignment(reopened, first), Ok(ParagraphAlignment::Center));
                    assert_eq!(editor.paragraph_alignment(reopened, second), Ok(ParagraphAlignment::Right));
                    assert_eq!(editor.body_font_ids_at(reopened, second_start), Ok(second_fonts));
                    assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
                    assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
                    assert_eq!(editor.body_underline_at(reopened, at(10)), Ok(BodyUnderline::Off));
                }
            };
            verify_files(&mut editor, "created", &expected, neighbor);

            let saved = editor.open_file(scratch.path().join("created.hwp")).unwrap();
            let rect = editor.caret_rect(saved, second_start).unwrap();
            let select_second = || {
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let view = state.view.get().page(width, height, state.preview.borrow().sheet());
                let scale = f64::from(dpi(hwnd)) / 96.0;
                let x = ((f64::from(view.left) + rect.x * f64::from(view.zoom)) * scale).round() as u16
                    + state.document_client_left(hwnd) as u16;
                let y = ((f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * scale)
                    .round() as u16 + state.tab_height.get() as u16;
                let point = LPARAM(((y as isize) << 16) | x as isize);
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
                }
                shortcut(state, hwnd, VK_RIGHT.0, false, true);
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                assert_eq!((snapshot.paragraph, snapshot.caret), (second, "다".len()));
            };
            select_second();
            let target_selection = selection();
            assert_eq!(state.preview.borrow().capture_body_style_selection().unwrap().current, neighbor);
            // 문단 스타일 적용 opens 스타일 (since 12-06): its list holds the document's styles,
            // the new one last, and opens on the caret paragraph's style.
            let names: Vec<_> = expected.iter().map(|(_, name)| name.clone()).collect();
            let seen = choose_in_style_dialog(hwnd, StylePick::Cancel, None);
            assert_eq!(seen.rows, names);
            assert_eq!(seen.selected, expected.iter().position(|(id, _)| *id == neighbor));
            assert_eq!(seen.current, ": 본문");
            assert_eq!(selection(), target_selection);
            assert_eq!(revision(), after);
            choose_in_style_dialog(hwnd, StylePick::Last, Some(move_selection));
            assert_eq!(revision(), after);
            assert_ne!(selection(), target_selection);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            select_second();
            choose_in_style_dialog(hwnd, StylePick::Last, None);
            assert_eq!(revision().revision, after.revision + 1);
            assert_eq!(selection(), target_selection);
            verify_files(&mut editor, "applied", &expected, created);
            // Choosing the style the paragraph already has adds no history.
            let seen = choose_in_style_dialog(hwnd, StylePick::Last, None);
            assert_eq!(seen.current, format!(": {NAME}"));
            assert_eq!(revision().revision, after.revision + 1);

            send_command(hwnd, MenuCommand::Undo);
            verify_files(&mut editor, "undid-application", &expected, neighbor);
            send_command(hwnd, MenuCommand::Undo);
            verify_files(&mut editor, "undid-creation", &catalog, neighbor);
            send_command(hwnd, MenuCommand::Redo);
            verify_files(&mut editor, "redid-creation", &expected, neighbor);
            send_command(hwnd, MenuCommand::Redo);
            verify_files(&mut editor, "redid-application", &expected, created);
        });
    }

    fn move_selection(hwnd: HWND) {
        let owner = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() };
        if let Some(owner) = owner {
            owner.preview.borrow_mut().move_horizontal(Direction::Right, true);
        }
    }

    #[test]
    fn body_style_dialog_applies_and_cancels_through_win32() {
        on_test_desktop("BodyStyleDialog", |_| {
            exercise_style_dialog(DocumentFormat::Hwp, "hwp");
            exercise_style_dialog(DocumentFormat::Hwpx, "hwpx");
        });
    }

    fn exercise_style_dialog(format: DocumentFormat, source_extension: &str) {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        // A dialog or message box nothing answers fails this test instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, String::new);
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        assert_eq!(MenuCommand::MergeBodySection as u16, 1508);
        assert_eq!(MenuCommand::ParagraphStyle as u16, 1509);

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = |byte| TextPosition { paragraph, byte };
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
        }).unwrap();
        let aligned = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
        let original = editor.set_body_underline(aligned, TextRange { paragraph, bytes: 6..10 }, true).unwrap();
        let original_id = editor.paragraph_style(original, paragraph).unwrap();
        let catalog = editor.paragraph_style_declarations(original).unwrap();
        let input = scratch.path().join(format!("source.{source_extension}"));
        let bytes = editor.encode_document(original, format).unwrap();
        std::fs::write(&input, &bytes).unwrap();
        state.open_document_path(hwnd, input.clone());
        let revision = || state.preview.borrow().page_with_version().unwrap().0;
        let before = revision();
        // Since 1d1ce4ad0 a plain body caret is a paragraph style target, so the command opens
        // 스타일 (a modal dialog since 12-06) here instead of asking for a range; cancelling it
        // changes nothing.
        let names: Vec<_> = catalog.iter().map(|(_, name)| name.clone()).collect();
        let seen = choose_in_style_dialog(hwnd, StylePick::Cancel, None);
        assert_eq!(seen.rows, names);
        assert_eq!(seen.selected, catalog.iter().position(|(id, _)| *id == original_id));
        assert!(seen.modal, "the window must hold its modal state while 스타일 is open");
        assert_eq!(revision(), before);
        crate::window::window_tabs_test::fail_on_modal_hook_failure();

        for _ in 0..3 {
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
        }
        for _ in 0..2 {
            shortcut(state, hwnd, VK_LEFT.0, false, true);
        }
        let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
        let selected = selection();
        assert_eq!((selected.start, selected.end), (1, 4));
        let capture = state.preview.borrow().capture_body_style_selection().unwrap();
        assert_eq!(capture.current, original_id);
        let (index, (chosen, _)) = capture.declarations.iter().enumerate()
            .find(|(_, (id, name))| *id != original_id && name == "본문").unwrap();
        let chosen = *chosen;

        let verify_files = |editor: &mut jueony_editor_native::Jueony, label: &str, expected| {
            let mut glyph_widths = Vec::new();
            for extension in ["hwp", "hwpx"] {
                let output = scratch.path().join(format!("{label}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
                assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(expected));
                assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), catalog);
                assert_eq!(editor.paragraph_alignment(reopened, paragraph), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
                assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
                assert_eq!(editor.body_underline_at(reopened, at(10)), Ok(BodyUnderline::Off));
                let layout = editor.page_layout(reopened, 0..1).unwrap();
                let glyph = layout.pages[0].text.iter()
                    .find(|run| run.text == "📝" && run.underline == BodyUnderline::Single).unwrap();
                glyph_widths.push(glyph.bounds.width);
            }
            glyph_widths
        };
        choose_in_style_dialog(hwnd, StylePick::Cancel, None);
        assert_eq!(revision(), before);
        assert_eq!(selection(), selected);
        let original_widths = verify_files(&mut editor, "before", original_id);
        choose_in_style_dialog(hwnd, StylePick::Row(index), Some(move_selection));
        assert_eq!(revision(), before);
        assert_ne!(selection(), selected);
        assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
        shortcut(state, hwnd, VK_LEFT.0, false, true);
        assert_eq!(selection(), selected);
        choose_in_style_dialog(hwnd, StylePick::Row(index), None);
        assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
        assert_eq!(selection(), selected);
        assert_eq!(state.preview.borrow().capture_body_style_selection().unwrap().current, chosen);
        let styled_widths = verify_files(&mut editor, "styled", chosen);
        for (&before, &styled) in original_widths.iter().zip(&styled_widths) {
            assert!(before > 0.0 && (before - styled).abs() < 0.1);
        }
        send_command(hwnd, MenuCommand::Undo);
        verify_files(&mut editor, "undone", original_id);
        send_command(hwnd, MenuCommand::Redo);
        verify_files(&mut editor, "redone", chosen);
        let fresh = scratch.path().join("reopened.hwpx");
        std::fs::copy(scratch.path().join("redone.hwpx"), &fresh).unwrap();
        state.open_document_path(hwnd, fresh);
        for _ in 0..3 {
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
        }
        for _ in 0..2 {
            shortcut(state, hwnd, VK_LEFT.0, false, true);
        }
        let reopened = state.preview.borrow();
        assert_eq!(reopened.capture_body_style_selection().unwrap().current, chosen);
        let glyph = reopened.page().unwrap().text.iter()
            .find(|run| run.text == "📝" && run.underline == BodyUnderline::Single).unwrap();
        assert!((glyph.bounds.width - styled_widths[1]).abs() < 0.1);
        assert!(std::fs::read(input).unwrap() == bytes);
        println!("{source_extension}: style selection, readback, late selection rejection and one Undo");
    }
}
