//! 검토 > 변경 내용 추적, 문서 이력 관리 and 문서 비교: the commands, which kinds of change the views
//! point out, and whose changes are recorded.

use super::*;
use crate::kept_versions_dialog::{Action, Versions};
use crate::preview::ShownChanges;
use jueony_editor_native::DocumentFormat;
use jueony_editor_native::tracked_changes::{KeptVersion, TrackChoice, TrackView, TrackedKind, set_track_author};

thread_local! {
    /// 변경 내용 보기: 삽입 및 삭제, 서식, and 안내문에 표시 (from 변경 내용 표시 설정 until switched).
    static SHOWN: Cell<(bool, bool, Option<bool>)> = const { Cell::new((true, true, None)) };
    /// 사용자 이름 변경: the name changes are recorded under when it is not 환경 설정's.
    static AUTHOR: RefCell<Option<String>> = const { RefCell::new(None) };
    static SYNC_ASKED: Cell<bool> = const { Cell::new(false) };
}

fn shown_changes() -> ShownChanges {
    let (text, formats, notes) = SHOWN.get();
    ShownChanges { text, formats, notes: notes.unwrap_or_else(|| crate::phrases::track_display().balloons) }
}

/// What the chosen view leaves out of the page. With the 안내문 on, the two views with 변경 내용
/// keep one side in the text and put the other beside it.
fn chosen_view() -> TrackView {
    let shown = shown_changes();
    let aside = shown.notes || !shown.text;
    match crate::hangul_chrome::review_view() {
        MenuCommand::ShowOriginalText => TrackView { hide_inserted: true, hide_deleted: false, old_shapes: true, plain: true },
        MenuCommand::ShowFinalText => TrackView { hide_inserted: false, hide_deleted: true, old_shapes: false, plain: true },
        MenuCommand::ShowOriginalWithChanges => TrackView { hide_inserted: aside, ..TrackView::default() },
        _ => TrackView { hide_deleted: aside, ..TrackView::default() },
    }
}

/// Whether a 검토 menu row has its check mark: the chosen view and the 변경 내용 보기 switches.
pub(super) fn review_command_checked(command: MenuCommand) -> bool {
    match command {
        MenuCommand::ShowOriginalText | MenuCommand::ShowOriginalWithChanges | MenuCommand::ShowFinalWithChanges
        | MenuCommand::ShowFinalText => crate::hangul_chrome::review_view() == command,
        MenuCommand::TrackShowText => shown_changes().text,
        MenuCommand::TrackShowFormats => shown_changes().formats,
        MenuCommand::TrackShowNotes => shown_changes().notes,
        MenuCommand::TrackShowMemos => crate::hangul_chrome::view_flag("메모"),
        MenuCommand::ToggleProofMarks => crate::hangul_chrome::view_flag("교정 부호"),
        _ => false,
    }
}

fn author() -> String {
    AUTHOR.with_borrow(Clone::clone).unwrap_or_else(crate::phrases::user_name)
}

/// The moment a version is kept, as Windows tells it.
fn local_time() -> [u16; 8] {
    windows::core::link!("kernel32.dll" "system" fn GetLocalTime(time: *mut windows::Win32::Foundation::SYSTEMTIME) -> ());
    let mut time = windows::Win32::Foundation::SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    [time.wYear, time.wMonth, time.wDayOfWeek, time.wDay, time.wHour, time.wMinute, time.wSecond, time.wMilliseconds]
}

fn file_label(path: Option<&Path>) -> String {
    path.and_then(Path::file_name).map_or_else(|| "현재 문서".to_owned(), |name| name.to_string_lossy().into_owned())
}

/// 문서 이력 관리's view of the document in the window.
struct OpenVersions<'a> {
    state: &'a WindowState,
}

impl Versions for OpenVersions<'_> {
    fn list(&self) -> Vec<KeptVersion> {
        self.state.preview.borrow().kept_versions()
    }

    fn keep(&self, owner: HWND, auto_save: bool) -> std::result::Result<(), &'static str> {
        let mut version = KeptVersion { time: local_time(), auto_save, ..KeptVersion::default() };
        let Some((name, description, locked)) = crate::review_dialogs::new_version(owner, &version.when(), &author()) else {
            return Ok(());
        };
        version.author = name;
        version.description = description;
        version.locked = locked;
        self.state.keep_version(&version).map_err(|_| "문서를 버전으로 저장할 수 없거나 이전 버전을 함께 남길 수 없어 저장하지 않았습니다.")
    }

    fn remove(&self, number: u32) -> std::result::Result<(), &'static str> {
        self.state.preview.borrow_mut().change_tracking(|editor, version| editor.remove_version(version, number))
            .map(|_| ()).map_err(|_| "버전을 지울 수 없습니다.")?;
        if self.list().iter().any(|version| version.number == number) {
            return Err("이 버전을 지우면 더 오래된 버전을 열 수 없게 되어 지우지 않았습니다.");
        }
        Ok(())
    }

    fn set_auto_save(&self, on: bool) -> std::result::Result<(), &'static str> {
        self.state.preview.borrow_mut().change_tracking(|editor, version| editor.set_version_auto_save(version, on))
            .map(|_| ()).map_err(|_| "자동 저장을 바꿀 수 없습니다.")
    }
}

impl WindowState {
    /// Whether 변경 내용 추적 is on, for the status bar's 변경 내용 [기록 중] field.
    pub(super) fn tracking_changes(&self) -> bool {
        self.preview.try_borrow().is_ok_and(|preview| preview.track_status().recording)
    }

    /// The marks to paint. A document shown in another view than the chosen one (just opened, or
    /// another tab) is asked to change once the window is idle.
    pub(super) fn tracked_change_marks(&self, hwnd: HWND, preview: &Preview) -> crate::preview::ChangeMarks {
        set_track_author(&author(), crate::phrases::track_display().record_format);
        let status = preview.track_status();
        if (status.tracked || status.recording) && status.view != chosen_view() && !SYNC_ASKED.replace(true) {
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(hwnd), WM_COMMAND, WPARAM(MenuCommand::TrackSyncView as usize), LPARAM(0))
            };
        }
        preview.change_marks(shown_changes())
    }

    /// Shows the document in the chosen view.
    pub(super) fn sync_track_view(&self, hwnd: HWND) {
        SYNC_ASKED.set(false);
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let status = preview.track_status();
        if (status.tracked || status.recording) && status.view != chosen_view() {
            preview.change_track_view(chosen_view());
            self.sync_active_tsf(&mut preview);
        }
        drop(preview);
        invalidate(hwnd);
    }

    pub(super) fn toggle_track_changes(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let status = self.preview.borrow().track_status();
        if status.recording && status.protected && !self.unlock_tracking(hwnd) {
            return;
        }
        set_track_author(&author(), crate::phrases::track_display().record_format);
        let on = !status.recording;
        let result = self.preview.borrow_mut().change_tracking(|editor, version| editor.set_tracking(version, on));
        match result {
            Ok(_) => {
                self.sync_track_view(hwnd);
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, if on {
                    "변경 내용 추적을 시작했습니다. 이제부터 바뀐 내용을 문서에 기록합니다."
                } else {
                    "변경 내용 추적을 끝냈습니다. 지금까지 기록한 변경 내용은 그대로 남아 있습니다."
                });
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 문서에서는 변경 내용 추적을 바꿀 수 없습니다."),
        }
        self.refresh_chrome();
    }

    /// Asks for the protection password; false when it was not given rightly.
    fn unlock_tracking(&self, hwnd: HWND) -> bool {
        self.file_prompt.set(true);
        let password = crate::review_dialogs::ask_password(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(password) = password else { return false };
        let right = self.preview.borrow().tracking_password_matches(&password);
        if !right {
            self.set_notice(hwnd, "암호가 맞지 않습니다.");
        }
        right
    }

    /// 사용자 이름 변경.
    pub(super) fn change_track_author(&self, hwnd: HWND) {
        if self.file_prompt.replace(true) {
            return;
        }
        let name = crate::review_dialogs::change_author(hwnd, &author());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(name) = name.filter(|name| !name.is_empty()) else { return };
        set_track_author(&name, crate::phrases::track_display().record_format);
        self.set_notice(hwnd, format!("이제부터 변경 내용을 {name} 이름으로 기록합니다."));
        AUTHOR.set(Some(name));
    }

    /// 변경 내용 보호: sets the password, or changes or takes away the one that is set.
    pub(super) fn protect_tracked_changes(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let protected = self.preview.borrow().track_status().protected;
        self.file_prompt.set(true);
        let new = if protected {
            crate::review_dialogs::change_password(hwnd).map(|(current, new)| (Some(current), new))
        } else {
            crate::review_dialogs::set_password(hwnd).map(|new| (None, Some(new)))
        };
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((current, new)) = new else { return };
        if current.is_some_and(|current| !self.preview.borrow().tracking_password_matches(&current)) {
            return self.set_notice(hwnd, "현재 암호가 맞지 않습니다.");
        }
        let result = self.preview.borrow_mut().change_tracking(|editor, version| editor.set_track_password(version, new.as_deref()));
        match result {
            Ok(_) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, if new.is_some() { "변경 내용을 보호합니다." } else { "변경 내용 보호를 해제했습니다." });
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "변경 내용 보호를 바꿀 수 없습니다."),
        }
    }

    /// 적용 (`apply`) or 적용 안 함 for `choice`; true when the document changed.
    fn resolve_changes(&self, hwnd: HWND, choice: &TrackChoice, apply: bool) -> bool {
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return false;
        }
        let status = self.preview.borrow().track_status();
        if !status.tracked {
            self.set_notice(hwnd, "변경 내용이 없습니다.");
            return false;
        }
        if status.protected {
            self.set_notice(hwnd, "변경 내용이 보호되어 있습니다. 변경 내용 보호를 해제한 뒤 적용하세요.");
            return false;
        }
        let result = self.preview.borrow_mut().resolve_tracked(choice, apply);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                true
            }
            Ok(false) => {
                self.set_notice(hwnd, "적용할 변경 내용이 없습니다.");
                false
            }
            Err(_) => {
                self.set_notice(hwnd, "이 변경 내용은 처리할 수 없습니다.");
                false
            }
        }
    }

    /// 문서에서 변경 내용 모두 적용.
    pub(super) fn accept_tracked_changes(&self, hwnd: HWND) {
        if self.resolve_changes(hwnd, &TrackChoice::All, true) {
            self.set_notice(hwnd, "문서의 변경 내용을 모두 적용했습니다.");
        }
    }

    /// 문서에서 변경 내용 모두 적용 안 함.
    pub(super) fn reject_tracked_changes(&self, hwnd: HWND) {
        if self.resolve_changes(hwnd, &TrackChoice::All, false) {
            self.set_notice(hwnd, "문서의 변경 내용을 모두 적용하지 않았습니다.");
        }
    }

    /// 표시된 변경 내용 모두 적용 and 적용 안 함: the kinds 변경 내용 보기 shows.
    pub(super) fn resolve_shown_changes(&self, hwnd: HWND, apply: bool) {
        let shown = shown_changes();
        let mut hidden = Vec::new();
        if !shown.text {
            hidden.extend([TrackedKind::Inserted, TrackedKind::Deleted]);
        }
        if !shown.formats {
            hidden.extend([TrackedKind::CharacterShape, TrackedKind::ParagraphShape, TrackedKind::Object]);
        }
        if self.resolve_changes(hwnd, &TrackChoice::Except(hidden), apply) {
            self.set_notice(hwnd, if apply { "표시된 변경 내용을 모두 적용했습니다." } else { "표시된 변경 내용을 모두 적용하지 않았습니다." });
        }
    }

    /// 적용 or 적용 안 함 for the one change at the caret, then on to the next (or previous) one.
    pub(super) fn resolve_change_at_caret(&self, hwnd: HWND, apply: bool, then: Option<bool>) {
        let change = self.preview.borrow().change_at_caret();
        let Some(id) = change else {
            self.set_notice(hwnd, "커서 위치에 변경 내용이 없습니다.");
            if let Some(forward) = then {
                self.step_tracked_change(hwnd, forward);
            }
            return;
        };
        if !self.resolve_changes(hwnd, &TrackChoice::Ids(vec![id]), apply) {
            return;
        }
        self.set_notice(hwnd, if apply { "변경 내용을 적용했습니다." } else { "변경 내용을 적용하지 않았습니다." });
        if let Some(forward) = then
            && self.preview.borrow().track_status().tracked
        {
            self.step_tracked_change(hwnd, forward);
        }
    }

    pub(super) fn accept_change_at_caret(&self, hwnd: HWND) {
        self.resolve_change_at_caret(hwnd, true, None);
    }

    pub(super) fn reject_change_at_caret(&self, hwnd: HWND) {
        self.resolve_change_at_caret(hwnd, false, None);
    }

    /// 이전/다음 변경 내용: moves to and selects the neighbouring change.
    pub(super) fn step_tracked_change(&self, hwnd: HWND, forward: bool) {
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let bounds = preview.step_tracked_change(forward);
        if bounds.is_none() {
            preview.show_notice("변경 내용이 없습니다.");
        }
        self.finish_find(hwnd, preview, bounds.flatten());
    }

    /// 원본, 원본 및 변경 내용, 최종본 및 변경 내용 and 최종본: how the pages themselves show the
    /// changes. The view is chosen even before tracking starts, as in Hangul.
    pub(super) fn show_tracked_view(&self, hwnd: HWND, view: MenuCommand) {
        crate::hangul_chrome::set_review_view(view);
        self.sync_track_view(hwnd);
        self.refresh_chrome();
    }

    /// 변경 내용 보기: 삽입 및 삭제, 서식, 안내문에 표시 and 메모 are switched one by one.
    pub(super) fn toggle_shown_changes(&self, hwnd: HWND, command: MenuCommand) {
        let (text, formats, notes) = SHOWN.get();
        match command {
            MenuCommand::TrackShowText => SHOWN.set((!text, formats, notes)),
            MenuCommand::TrackShowFormats => SHOWN.set((text, !formats, notes)),
            MenuCommand::TrackShowNotes => SHOWN.set((text, formats, Some(!shown_changes().notes))),
            _ => crate::hangul_chrome::toggle_view_flag("메모"),
        }
        self.sync_track_view(hwnd);
        self.refresh_chrome();
    }


    fn keep_version(&self, version: &KeptVersion) -> std::result::Result<(), DocumentError> {
        let format = self.preview.borrow().preferred_format();
        self.preview.borrow_mut().change_tracking(|editor, at| editor.keep_version(at, version, format)).map(|_| ())
    }

    /// 저장할 때 자동 저장: keeps a version of the document about to be saved, when its versions ask
    /// for it and something changed since the last save.
    pub(super) fn keep_version_on_save(&self) {
        let newest = {
            let preview = self.preview.borrow();
            if !preview.has_unsaved_changes() {
                return;
            }
            preview.kept_versions().pop()
        };
        if newest.is_some_and(|newest| newest.auto_save) {
            let version = KeptVersion {
                time: local_time(), author: author(), description: "자동 저장".to_owned(), auto_save: true, ..KeptVersion::default()
            };
            let _ = self.keep_version(&version);
        }
    }

    /// 문서 이력 관리: the versions kept inside this document.
    pub(super) fn manage_kept_versions(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) || !self.begin_file_prompt(hwnd) {
            return;
        }
        let action = crate::kept_versions_dialog::manage(hwnd, &OpenVersions { state: self });
        let label = file_label(self.preview.borrow().file_path());
        match action {
            Some(Action::Compare(first, second)) => {
                let (old, new) = {
                    let preview = self.preview.borrow();
                    let new = second.map_or_else(|| preview.own_document_bytes(), |number| preview.kept_version_bytes(number));
                    (preview.kept_version_bytes(first), new)
                };
                let newer = second.map_or_else(|| "현재 문서".to_owned(), |number| format!("버전 {number}"));
                let result = match (old, new) {
                    (Some(old), Some(new)) => crate::compare_window::compare(
                        hwnd, (format!("{label} — 버전 {first}"), &old), (format!("{label} — {newer}"), &new)),
                    _ => Err("선택한 버전의 내용을 읽을 수 없습니다."),
                };
                if let Err(notice) = result {
                    self.set_notice(hwnd, notice);
                }
                self.end_file_prompt(hwnd);
            }
            Some(Action::Open(number)) => {
                let bytes = self.preview.borrow().kept_version_bytes(number);
                self.end_file_prompt(hwnd);
                let Some(bytes) = bytes else {
                    return self.set_notice(hwnd, "선택한 버전의 내용을 읽을 수 없습니다.");
                };
                let format = if bytes.starts_with(b"PK") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
                let opened = self.preview.borrow().kept_version_document(&bytes, format);
                let Ok(opened) = opened else {
                    return self.set_notice(hwnd, "선택한 버전을 열 수 없습니다.");
                };
                if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
                    return;
                }
                self.persist_document_view_before_transition(hwnd);
                if self.publish_document_tab(hwnd, opened) {
                    self.set_notice(hwnd, format!("버전 {number}을 새 탭에 열었습니다. 원래 문서는 그대로입니다."));
                }
                return;
            }
            None => self.end_file_prompt(hwnd),
        }
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    /// 문서 비교: the open document (or a chosen one) against another, side by side.
    pub(super) fn compare_documents(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) || !self.begin_file_prompt(hwnd) {
            return;
        }
        let current = self.preview.borrow().file_path().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
        let result = match crate::review_dialogs::documents_to_compare(hwnd, &current, "") {
            None => Ok(()),
            Some((old, new)) => {
                // The document in the window is compared as it is now, saved or not.
                let read = |path: &Path| {
                    let preview = self.preview.borrow();
                    if preview.file_path() == Some(path) { preview.own_document_bytes() } else { std::fs::read(path).ok() }
                };
                match (read(&old), read(&new)) {
                    (Some(left), Some(right)) => crate::compare_window::compare(
                        hwnd, (file_label(Some(&old)), &left), (file_label(Some(&new)), &right)),
                    _ => Err("비교할 문서 파일을 읽을 수 없습니다."),
                }
            }
        };
        self.end_file_prompt(hwnd);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Err(notice) = result {
            self.set_notice(hwnd, notice);
        }
        invalidate(hwnd);
    }
}
