//! N013 real-window checks: menu 1899 (import only versus import and apply) and
//! menu 1705 (every number declaration of the profile in one approval).

use std::{
    cell::{Cell, RefCell}, collections::VecDeque, path::{Path, PathBuf}, time::{Duration, Instant},
};

use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange,
    view_preferences::{DocumentContentFingerprint, ViewPreferencesStore},
    workspaces::{WorkspaceCommand, WorkspaceStore},
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{SetActiveWindow, SetFocus, VK_RETURN, VK_UP},
        WindowsAndMessaging::{
            EndDialog, EndMenu, FindWindowExW, GWLP_USERDATA, GetDlgItem, GetDlgItemTextW, GetWindowLongPtrW,
            GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDNO, IDOK, IDYES, IsWindowVisible, KillTimer,
            PostMessageW, SW_SHOWNOACTIVATE, SendMessageW, SetTimer, ShowWindow, WM_COMMAND, WM_KEYDOWN,
        },
    },
};
use windows::core::{PCWSTR, w};

use super::{DECLARED_KEYS_CURRENT, DECLARED_KEYS_REJECTED, DECLARED_KEYS_REVIEW_TITLE, DECLARED_KEYS_TITLE};
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use crate::window::{
    HWND, MenuCommand, POINT, Window, WindowState, on_test_desktop,
    window_body_font::tests::send_command, window_tabs_test::shortcut,
};

#[derive(Clone, Copy, Debug)]
enum Step {
    /// The institution import review: accept or cancel.
    Confirm(bool),
    /// A popup list, counted from its last row (1 is the last row).
    Popup(u8),
    /// The declared-number question: yes or no.
    Question(bool),
    /// The read-only list of declarations that cannot be bound.
    Inspect,
}

thread_local! {
    static SCRIPT: RefCell<VecDeque<Step>> = const { RefCell::new(VecDeque::new()) };
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
    static SWAP: RefCell<Option<(PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
    /// The topmost unanswered dialog or menu the watchdog saw, since when, and its last tick.
    static STUCK: Cell<Option<(HWND, Instant, Instant)>> = const { Cell::new(None) };
}

/// Timers on the test window: the scripted steps, and the watchdog behind them.
const DRIVE_TIMER: usize = 877;
const WATCH_TIMER: usize = 878;
/// How long a dialog or menu may wait unanswered before the watchdog closes it.
const STUCK_LIMIT: Duration = Duration::from_secs(20);

/// Closes whatever dialog or menu of the test window's thread nothing answers, so a failed step or
/// an unexpected message box (such as a file error after `open_document_path`) fails the test
/// with a reason instead of leaving its modal loop, and the rest of the binary, waiting forever.
/// Dropping it, also while a failed check unwinds, stops both timers and clears what the steps
/// left for the product's test hooks.
struct Watchdog(HWND);

impl Watchdog {
    fn start(hwnd: HWND) -> Self {
        STUCK.set(None);
        assert_ne!(unsafe { SetTimer(Some(hwnd), WATCH_TIMER, 250, Some(watch)) }, 0);
        Self(hwnd)
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.0), DRIVE_TIMER);
            let _ = KillTimer(Some(self.0), WATCH_TIMER);
        }
        SCRIPT.with(|script| script.borrow_mut().clear());
        SWAP.take();
        STUCK.set(None);
        crate::file_dialog::STYLE_GALLERY_REQUEST.take();
        crate::file_dialog::modal_test::FORM_SAVE_REQUEST.take();
        crate::file_dialog::modal_test::DOCUMENT_SAVE_FORMAT_REQUEST.take();
    }
}

/// A visible dialog (`#32770`) or menu (`#32768`) owned by the thread of the test window.
struct Modal {
    window: HWND,
    menu: bool,
    title: String,
}

/// The open dialogs and menus of `owner`'s thread, menus first, each class topmost first.
fn open_modals(owner: HWND) -> Vec<Modal> {
    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    let mut open = Vec::new();
    for (class, menu) in [(w!("#32768"), true), (w!("#32770"), false)] {
        let mut after = None;
        while let Ok(window) = unsafe { FindWindowExW(None, after, class, PCWSTR::null()) } {
            after = Some(window);
            if unsafe { GetWindowThreadProcessId(window, None) } != thread || !unsafe { IsWindowVisible(window) }.as_bool() {
                continue;
            }
            let mut units = [0u16; 256];
            let count = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
            open.push(Modal { window, menu, title: String::from_utf16_lossy(&units[..count]) });
        }
    }
    open
}

/// Cancels every open dialog and menu: a dialog with a Cancel button is cancelled through it, and
/// one without (a yes/no question) is ended as cancelled.
fn dismiss(open: &[Modal]) {
    let _ = unsafe { EndMenu() };
    for modal in open.iter().filter(|modal| !modal.menu) {
        unsafe {
            if GetDlgItem(Some(modal.window), IDCANCEL.0).is_ok() {
                let _ = PostMessageW(Some(modal.window), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0));
            } else {
                let _ = EndDialog(modal.window, IDCANCEL.0 as isize);
            }
        }
    }
}

unsafe extern "system" fn watch(owner: HWND, _: u32, _: usize, _: u32) {
    crate::file_dialog::modal_test::contained("N013 gallery watchdog", (), || {
        let open = open_modals(owner);
        let Some(top) = open.first().map(|modal| modal.window) else {
            STUCK.set(None);
            return;
        };
        // The clock runs while one modal loop waits: a new topmost window, or a gap in the ticks
        // (the test ran outside any modal loop), starts it again.
        let now = Instant::now();
        let since = match STUCK.get() {
            Some((window, since, last)) if window == top && now - last < Duration::from_secs(2) => since,
            _ => now,
        };
        if now - since < STUCK_LIMIT {
            STUCK.set(Some((top, since, now)));
            return;
        }
        STUCK.set(None);
        let unanswered = SCRIPT.with(|script| script.take());
        let titles: Vec<_> = open.iter().map(|modal| modal.title.as_str()).collect();
        crate::file_dialog::modal_test::record_hook_failure(format!(
            "nothing answered {titles:?} for {} s (steps left: {unanswered:?}); cancelled them",
            STUCK_LIMIT.as_secs(),
        ));
        dismiss(&open);
    });
}

fn dialog(title: &str) -> Option<HWND> {
    let title: Vec<_> = title.encode_utf16().chain([0]).collect();
    unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }.ok()
}

/// Replaces the profile while its approval is on screen.
fn swap_profile() {
    if let Some((path, bytes)) = SWAP.take() {
        std::fs::write(path, bytes).expect("replace the synthetic profile during its approval");
    }
}

/// A failed check here is recorded rather than unwound across the window procedure; the dialog
/// it leaves open is the watchdog's to close.
unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    crate::file_dialog::modal_test::contained("N013 gallery step", (), || drive_step(owner));
}

fn drive_step(owner: HWND) {
    let Some(step) = SCRIPT.with(|script| script.borrow().front().copied()) else { return };
    let done = || { SCRIPT.with(|script| script.borrow_mut().pop_front()); };
    match step {
        Step::Confirm(accept) => {
            let Some(review) = dialog("기관 스타일 가져오기 확인") else { return };
            done();
            swap_profile();
            let button = if accept { IDOK.0 as usize } else { IDCANCEL.0 as usize };
            unsafe {
                SendMessageW(review, WM_COMMAND, Some(WPARAM(button)), None);
                if accept {
                    SendMessageW(review, WM_COMMAND, Some(WPARAM(button)), None);
                }
            }
        }
        Step::Popup(rows_from_end) => {
            done();
            unsafe {
                for key in std::iter::repeat_n(VK_UP, usize::from(rows_from_end)).chain([VK_RETURN]) {
                    let _ = PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(1));
                }
            }
        }
        Step::Question(accept) => {
            let Some(question) = dialog(DECLARED_KEYS_TITLE) else { return };
            done();
            if let Ok(field) = unsafe { FindWindowExW(Some(question), None, w!("Static"), PCWSTR::null()) } {
                let mut units = [0u16; 2048];
                let count = unsafe { GetWindowTextW(field, &mut units) }.max(0) as usize;
                SHOWN.replace(String::from_utf16_lossy(&units[..count]));
            }
            swap_profile();
            let button = if accept { IDYES } else { IDNO };
            unsafe { SendMessageW(question, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
        }
        Step::Inspect => {
            let Some(list) = dialog(DECLARED_KEYS_REVIEW_TITLE) else { return };
            done();
            let mut units = [0u16; 2048];
            let count = unsafe { GetDlgItemTextW(list, 610, &mut units) } as usize;
            SHOWN.replace(String::from_utf16_lossy(&units[..count]));
            unsafe { SendMessageW(list, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
        }
    }
}

fn run(hwnd: HWND, command: MenuCommand, profile: &Path, steps: &[Step]) {
    SCRIPT.with(|script| *script.borrow_mut() = steps.iter().copied().collect());
    SHOWN.take();
    crate::file_dialog::STYLE_GALLERY_REQUEST.set(Some((profile.to_owned(), false)));
    assert_ne!(unsafe { SetTimer(Some(hwnd), DRIVE_TIMER, 100, Some(drive)) }, 0);
    send_command(hwnd, command);
    let _ = unsafe { KillTimer(Some(hwnd), DRIVE_TIMER) };
    // A failed step or a dialog the watchdog had to close is the reason for what follows.
    crate::window::window_tabs_test::fail_on_modal_hook_failure();
    assert!(crate::file_dialog::STYLE_GALLERY_REQUEST.take().is_none(), "the profile picker was not opened");
    let unanswered = SCRIPT.with(|script| script.take()).len();
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
    assert_eq!(unanswered, 0, "unanswered steps; notice: {:?}", state.preview.borrow().notice());
    assert!(SWAP.take().is_none(), "the approval that replaces the profile was not shown");
}

/// An institution profile whose single definition is exported from a stored style of `format`.
fn author_profile(scratch: &Path, format: DocumentFormat, ext: &str) -> serde_json::Value {
    // Each call writes into its own folder: the export refuses an existing package (TargetExists),
    // and a test may author the same format twice, for a profile and for its replacement. The
    // folder is declared first so the author closes its files before the folder is removed.
    let own = tempfile::tempdir_in(scratch).unwrap();
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let (styled, style) = author.create_paragraph_style(blank, 0, "기관 제목").unwrap();
    let seed = own.path().join(format!("seed.{ext}"));
    std::fs::write(&seed, author.encode_document(styled, format).unwrap()).unwrap();
    let seeded = author.open_file(seed).unwrap();
    let package = own.path().join(format!("package-{ext}.json"));
    author.export_portable_paragraph_styles(seeded, style, &package).unwrap();
    let package: serde_json::Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
    serde_json::json!({
        "format": "jueony-style-gallery-profile", "version": 1,
        "id": "test.institution", "name": "합성 기관 보고서", "organization": "합성 기관",
        "gallery": [{ "id": "report", "label": "보고서", "package": package }],
        "shortcuts": [{ "slot": 2, "styleName": "기관 제목" }],
    })
}

#[test]
fn n013_gallery_import_only_and_apply_are_separate_edits_in_both_formats() {
    on_test_desktop("N013GalleryImportApply", |_| {
        crate::window::window_body_style::set_test_style_menu_position(POINT { x: 64, y: 64 });
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _watchdog = Watchdog::start(hwnd);
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        state.load_view_profile(profile);

        let paragraph = Paragraph { section: 0, index: 0 };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let notice = || state.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        let imported = || state.preview.borrow().stored_body_styles().unwrap().1.into_iter()
            .find(|(_, name)| name == "기관 제목").map(|(id, _)| id);
        let current = || state.preview.borrow().current_body_style_id();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let gallery = serde_json::to_vec(&author_profile(scratch.path(), format, ext)).unwrap();
            let json = scratch.path().join(format!("gallery-{ext}.json"));
            std::fs::write(&json, &gallery).unwrap();
            let mut replaced = author_profile(scratch.path(), format, ext);
            replaced["organization"] = serde_json::json!("교체된 합성 기관");
            let replaced = serde_json::to_vec(&replaced).unwrap();

            let mut editor = jueony_editor_native::open();
            let created = editor.create_document().unwrap();
            let created = editor.replace_text(ReplaceText {
                version: created, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성🙂 원문",
            }).unwrap();
            let bytes = editor.encode_document(created, format).unwrap();
            let input = scratch.path().join(format!("target.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            let reopen = |label: &str| {
                let path = scratch.path().join(format!("{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(path).unwrap();
                assert_eq!(reader.paragraph(saved, paragraph), Ok("합성🙂 원문"), "{label}");
                let declared = reader.paragraph_style_declarations(saved).unwrap().into_iter()
                    .find(|(_, name)| name == "기관 제목").map(|(id, _)| id);
                (declared, reader.paragraph_style(saved, paragraph).unwrap())
            };

            state.open_document_path(hwnd, input.clone());
            let opened = version();
            assert_eq!((imported(), current()), (None, Some(0)), "{ext}: clean body");

            // Cancelling the review and a profile replaced during the review change nothing.
            run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(false)]);
            assert_eq!((version(), imported()), (opened, None), "{ext}: cancelled review");
            SWAP.set(Some((json.clone(), replaced.clone())));
            run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(true)]);
            assert_eq!((version(), imported()), (opened, None), "{ext}: replaced profile");
            assert!(notice().contains("기관 프로필 또는 활성 업무가 변경"), "{ext}: {}", notice());
            assert!(state.preview.borrow().dirty_version().is_none());
            std::fs::write(&json, &gallery).unwrap();

            // Import only: one edit adds the definition and the body keeps its style.
            run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(true), Step::Popup(1)]);
            let style = imported().unwrap_or_else(|| panic!("{ext}: import failed: {}", notice()));
            assert_eq!(version().revision, opened.revision + 1, "{ext}: import is one edit");
            assert_eq!(current(), Some(0), "{ext}: import only leaves the paragraph style");
            assert!(notice().starts_with(super::super::GALLERY_IMPORT_ONLY_NOTICE), "{ext}: {}", notice());
            // The profile declares Ctrl+2; the import approval binds it in the same step.
            assert!(notice().contains("번호 선언 1개를 배정"), "{ext}: {}", notice());
            assert_eq!(reopen("import-only"), (Some(style), 0));
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!((imported(), current()), (None, Some(0)), "{ext}: one Undo removes the definition");
            assert_eq!(reopen("import-only-undo"), (None, 0));

            // Import and apply: the application is a second edit with its own Undo.
            state.open_document_path(hwnd, input.clone());
            let opened = version();
            run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(true), Step::Popup(2)]);
            let style = imported().unwrap_or_else(|| panic!("{ext}: import failed: {}", notice()));
            assert_eq!(version().revision, opened.revision + 2, "{ext}: import and apply are two edits");
            assert_eq!(current(), Some(style));
            assert!(notice().starts_with("가져온 기관 스타일을 적용했습니다."), "{ext}: {}", notice());
            assert_eq!(reopen("applied"), (Some(style), style));
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!((imported(), current()), (Some(style), Some(0)), "{ext}: first Undo keeps the definition");
            assert_eq!(reopen("applied-undo"), (Some(style), 0));
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!((imported(), current()), (None, Some(0)), "{ext}: second Undo removes the definition");
            send_command(hwnd, MenuCommand::Redo);
            send_command(hwnd, MenuCommand::Redo);
            assert_eq!((imported(), current()), (Some(style), Some(style)), "{ext}: Redo restores both edits");

            // A document that already changed is not an import target: the picker stays closed.
            let dirty = version();
            crate::file_dialog::STYLE_GALLERY_REQUEST.set(Some((json.clone(), true)));
            send_command(hwnd, MenuCommand::ImportStyleGallery);
            assert!(crate::file_dialog::STYLE_GALLERY_REQUEST.take().is_some(), "{ext}: a changed document opened the picker");
            assert!(notice().contains("변경 사항을 저장한 뒤"), "{ext}: {}", notice());
            assert_eq!(version(), dirty);

            assert_eq!(std::fs::read(&input).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            assert_eq!(std::fs::read(&json).unwrap(), gallery, "{ext}: the profile is not rewritten");
            println!("N013 {ext}: import only, import and apply, separate Undo, replaced profile, reopen");
        }
    });
}

#[test]
fn n013_gallery_declared_digits_apply_in_one_approval_in_both_formats() {
    on_test_desktop("N013GalleryDeclaredDigits", |_| {
        crate::window::window_body_style::set_test_style_menu_position(POINT { x: 64, y: 64 });
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _watchdog = Watchdog::start(hwnd);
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

        let paragraph = Paragraph { section: 0, index: 0 };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let notice = || state.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        let current = || state.preview.borrow().current_body_style_id();
        let command = MenuCommand::ApplyStyleGalleryShortcuts;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut profile = author_profile(scratch.path(), format, ext);
            let gallery = serde_json::to_vec(&profile).unwrap();
            let json = scratch.path().join(format!("gallery-{ext}.json"));
            std::fs::write(&json, &gallery).unwrap();
            let alignment = &mut profile["gallery"][0]["package"]["styles"][0]["para"]["alignment"];
            *alignment = serde_json::json!(if *alignment == "center" { "left" } else { "center" });
            let different = scratch.path().join(format!("different-{ext}.json"));
            std::fs::write(&different, serde_json::to_vec(&profile).unwrap()).unwrap();
            profile["shortcuts"] = serde_json::json!([]);
            let silent = scratch.path().join(format!("silent-{ext}.json"));
            std::fs::write(&silent, serde_json::to_vec(&profile).unwrap()).unwrap();

            let mut editor = jueony_editor_native::open();
            let created = editor.create_document().unwrap();
            let created = editor.replace_text(ReplaceText {
                version: created, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성🙂 원문",
            }).unwrap();
            let plain = scratch.path().join(format!("plain.{ext}"));
            std::fs::write(&plain, editor.encode_document(created, format).unwrap()).unwrap();

            // Without the institution style the declaration is listed and nothing is assigned.
            state.open_document_path(hwnd, plain.clone());
            // The HWP pass ends by restoring Ctrl+2 from the saved record, which leaves those keys
            // (of another document) in this window session; each format starts from an empty one.
            state.user_style_shortcuts.replace(None);
            let unbound = version();
            run(hwnd, command, &json, &[Step::Inspect]);
            let listed = SHOWN.take();
            assert!(listed.contains("Ctrl+2: 기관 제목") && listed.contains("문서에 이 이름의 문단 스타일 없음"), "{ext}: {listed}");
            assert_eq!(notice(), DECLARED_KEYS_REJECTED);
            assert!(state.user_style_shortcuts.borrow().is_none());
            run(hwnd, command, &silent, &[]);
            assert!(notice().contains("번호 선언이 없습니다"), "{ext}: {}", notice());
            assert_eq!(version(), unbound);

            // The saved copy holds the imported definition while the paragraph keeps the default style.
            run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(true), Step::Popup(1)]);
            let input = scratch.path().join(format!("styled.{ext}"));
            state.preview.borrow_mut().save_new_file(input.clone()).unwrap();
            let bytes = std::fs::read(&input).unwrap();
            state.open_document_path(hwnd, input.clone());
            state.user_style_shortcuts.replace(None);
            let style = state.preview.borrow().stored_body_styles().unwrap().1.into_iter()
                .find(|(_, name)| name == "기관 제목").unwrap().0;
            let opened = version();
            assert_eq!(current(), Some(0));
            let prefs = ViewPreferencesStore::open_document(&view_dir, workspace, &input.canonicalize().unwrap()).unwrap();
            let fingerprint = DocumentContentFingerprint::of(&bytes);
            let saved_digit = || prefs.load_style_shortcuts().unwrap()
                .and_then(|saved| saved.slots(&fingerprint).map(|slots| slots[2].as_ref().map(|choice| choice.id)));

            // The same name with another definition is refused.
            run(hwnd, command, &different, &[Step::Inspect]);
            let listed = SHOWN.take();
            assert!(listed.contains("같은 이름 · 다른 정의"), "{ext}: {listed}");
            assert_eq!(notice(), DECLARED_KEYS_REJECTED);
            assert_eq!(saved_digit(), None);

            // Declining the question and a profile replaced during the question assign nothing.
            run(hwnd, command, &json, &[Step::Question(false)]);
            let question = SHOWN.take();
            for expected in [format!("합성 업무 (ID {})", workspace.get()), input.display().to_string(),
                "기관 프로필: 합성 기관 · 합성 기관 보고서 (test.institution)".to_owned(),
                format!("Ctrl+2: 기본 동작 → [{style}] 기관 제목"), "현재 저장본에 배정을 저장".to_owned()]
            {
                assert!(question.contains(&expected), "{ext}: missing {expected} in {question}");
            }
            assert_eq!(saved_digit(), None);
            assert!(state.user_style_shortcuts.borrow().is_none());
            SWAP.set(Some((json.clone(), std::fs::read(&different).unwrap())));
            run(hwnd, command, &json, &[Step::Question(true)]);
            assert!(notice().contains("기관 프로필 또는 활성 업무가 변경"), "{ext}: {}", notice());
            assert_eq!(saved_digit(), None);
            assert!(state.user_style_shortcuts.borrow().is_none());
            std::fs::write(&json, &gallery).unwrap();

            // One approval binds the declared number and saves it with the document.
            run(hwnd, command, &json, &[Step::Question(true)]);
            assert!(notice().contains("번호 선언 1개"), "{ext}: {}", notice());
            assert_eq!(saved_digit(), Some(Some(style)));
            assert_eq!(version(), opened, "{ext}: assigning numbers is not a document edit");
            run(hwnd, command, &json, &[]);
            assert_eq!(notice(), DECLARED_KEYS_CURRENT);

            // The number applies the institution style, survives a reopen, and undoes once.
            shortcut(state, hwnd, u16::from(b'2'), true, false);
            assert_eq!(current(), Some(style), "{ext}: {}", notice());
            assert_eq!(version().revision, opened.revision + 1);
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(current(), Some(0));
            state.open_document_path(hwnd, input.clone());
            state.user_style_shortcuts.replace(None);
            shortcut(state, hwnd, u16::from(b'2'), true, false);
            assert_eq!(current(), Some(style), "{ext}: restored after reopening: {}", notice());
            let copy = scratch.path().join(format!("digit.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(copy).unwrap();
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(style));
            assert_eq!(reader.paragraph(saved, paragraph), Ok("합성🙂 원문"));

            assert_eq!(std::fs::read(&input).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            assert_eq!(std::fs::read(&json).unwrap(), gallery, "{ext}: the profile is not rewritten");
            println!("N013 {ext}: declared digits listed, refused, declined, replaced, approved, reopened");
        }
    });
}

#[test]
fn n013_gallery_import_before_first_save_applies_and_saves_in_both_formats() {
    use crate::file_dialog::modal_test::{DOCUMENT_SAVE_FORMAT_REQUEST, FORM_SAVE_REQUEST};
    on_test_desktop("N013GalleryBeforeFirstSave", |_| {
        crate::window::window_body_style::set_test_style_menu_position(POINT { x: 64, y: 64 });
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _watchdog = Watchdog::start(hwnd);
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        state.load_view_profile(profile);
        let gallery = serde_json::to_vec(&author_profile(scratch.path(), DocumentFormat::Hwpx, "hwpx")).unwrap();
        let json = scratch.path().join("gallery.json");
        std::fs::write(&json, &gallery).unwrap();

        let paragraph = Paragraph { section: 0, index: 0 };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let notice = || state.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        let imported = || state.preview.borrow().stored_body_styles().unwrap().1.into_iter()
            .find(|(_, name)| name == "기관 제목").map(|(id, _)| id);
        assert!(state.preview.borrow().file_path().is_none(), "the window starts with a never-saved document");
        let created = version();

        run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(false)]);
        assert_eq!((version(), imported()), (created, None), "cancelled review");
        run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(true), Step::Popup(2)]);
        let style = imported().unwrap_or_else(|| panic!("import before the first save failed: {}", notice()));
        assert_eq!(version().revision, created.revision + 2, "import and apply are two edits");
        assert_eq!(state.preview.borrow().current_body_style_id(), Some(style));
        assert!(state.preview.borrow().file_path().is_none(), "importing does not save");

        // The first save may choose either format. The dialog's file type decides the format and the
        // extension (a name typed under the HWPX type gains ".hwpx"), so this picks the type the way a
        // user does. A never-saved document offers HWPX first; once it is saved as HWP, Save As offers HWP.
        for (ext, initial, target) in [
            ("hwp", DocumentFormat::Hwpx, DocumentFormat::Hwp),
            ("hwpx", DocumentFormat::Hwp, DocumentFormat::Hwpx),
        ] {
            let path = scratch.path().join(format!("first-save.{ext}"));
            DOCUMENT_SAVE_FORMAT_REQUEST.set(Some((initial, target)));
            FORM_SAVE_REQUEST.set(Some((path.clone(), false)));
            send_command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none(), "{ext}: save dialog");
            assert!(DOCUMENT_SAVE_FORMAT_REQUEST.take().is_none(), "{ext}: save dialog file type");
            crate::window::window_tabs_test::fail_on_modal_hook_failure();
            // The Shell may return another spelling of the scratch folder, so compare the name only.
            assert_eq!(state.preview.borrow().file_path().and_then(Path::file_name), path.file_name(),
                "{ext}: saved under the typed name");
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(path).unwrap();
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(style), "{ext}");
            assert!(reader.paragraph_style_declarations(saved).unwrap().contains(&(style, "기관 제목".into())), "{ext}");
        }
        send_command(hwnd, MenuCommand::Undo);
        send_command(hwnd, MenuCommand::Undo);
        assert_eq!(imported(), None, "two Undo steps remove the application and the import");
        assert_eq!(std::fs::read(&json).unwrap(), gallery, "the profile is not rewritten");
        println!("N013: never-saved document imported, applied and saved as HWP and HWPX");
    });
}

#[test]
fn n013_gallery_import_binds_declared_digits_and_restores_them_after_save_in_both_formats() {
    on_test_desktop("N013GalleryImportDigits", |_| {
        crate::window::window_body_style::set_test_style_menu_position(POINT { x: 64, y: 64 });
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _watchdog = Watchdog::start(hwnd);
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

        let paragraph = Paragraph { section: 0, index: 0 };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let notice = || state.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        let current = || state.preview.borrow().current_body_style_id();
        let imported = || state.preview.borrow().stored_body_styles().unwrap().1.into_iter()
            .find(|(_, name)| name == "기관 제목").map(|(id, _)| id);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut declaring = author_profile(scratch.path(), format, ext);
            let gallery = serde_json::to_vec(&declaring).unwrap();
            let json = scratch.path().join(format!("gallery-{ext}.json"));
            std::fs::write(&json, &gallery).unwrap();
            declaring["shortcuts"] = serde_json::json!([
                { "slot": 2, "styleName": "기관 제목" }, { "slot": 3, "styleName": "프로필에 없는 이름" },
            ]);
            let unknown = scratch.path().join(format!("unknown-{ext}.json"));
            std::fs::write(&unknown, serde_json::to_vec(&declaring).unwrap()).unwrap();

            let mut editor = jueony_editor_native::open();
            let created = editor.create_document().unwrap();
            let created = editor.replace_text(ReplaceText {
                version: created, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성🙂 원문",
            }).unwrap();
            let input = scratch.path().join(format!("declared.{ext}"));
            std::fs::write(&input, editor.encode_document(created, format).unwrap()).unwrap();

            // A declaration of an unknown style: the definitions are imported, the
            // reasons are listed and no number changes (all or none).
            state.open_document_path(hwnd, input.clone());
            state.user_style_shortcuts.replace(None);
            run(hwnd, MenuCommand::ImportStyleGallery, &unknown, &[Step::Confirm(true), Step::Popup(1), Step::Inspect]);
            let listed = SHOWN.take();
            assert!(listed.contains("Ctrl+3: 프로필에 없는 이름") && listed.contains("프로필에 이 이름의 정의 없음"),
                "{ext}: {listed}");
            assert!(imported().is_some(), "{ext}: the definitions are imported");
            assert!(notice().contains(DECLARED_KEYS_REJECTED), "{ext}: {}", notice());
            assert!(state.user_style_shortcuts.borrow().is_none(), "{ext}: no number changes");

            // The import review lists Ctrl+2; its approval binds it after the import.
            state.open_document_path(hwnd, input.clone());
            state.user_style_shortcuts.replace(None);
            let opened = version();
            run(hwnd, MenuCommand::ImportStyleGallery, &json, &[Step::Confirm(true), Step::Popup(1)]);
            let style = imported().unwrap_or_else(|| panic!("{ext}: import failed: {}", notice()));
            assert_eq!(version().revision, opened.revision + 1, "{ext}: binding numbers is not a document edit");
            assert!(notice().contains("번호 선언 1개를 배정"), "{ext}: {}", notice());
            shortcut(state, hwnd, u16::from(b'2'), true, false);
            assert_eq!(current(), Some(style), "{ext}: Ctrl+2 applies the imported style: {}", notice());
            assert_eq!(version().revision, opened.revision + 2, "{ext}: the application is one edit");
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(current(), Some(0), "{ext}: one Undo");

            // Saving stores the session number with the saved content.
            send_command(hwnd, MenuCommand::Save);
            assert!(state.preview.borrow().dirty_version().is_none(), "{ext}: saved: {}", notice());
            let bytes = std::fs::read(&input).unwrap();
            let prefs = ViewPreferencesStore::open_document(&view_dir, workspace, &input.canonicalize().unwrap()).unwrap();
            let fingerprint = DocumentContentFingerprint::of(&bytes);
            let saved_digit = prefs.load_style_shortcuts().unwrap()
                .and_then(|saved| saved.slots(&fingerprint).map(|slots| slots[2].as_ref().map(|choice| choice.id)));
            assert_eq!(saved_digit, Some(Some(style)), "{ext}: the declared number is stored with the saved file");

            // A restart restores it: a fresh session reopens the file and Ctrl+2 applies the style.
            state.user_style_shortcuts.replace(None);
            state.open_document_path(hwnd, input.clone());
            assert_eq!(current(), Some(0));
            shortcut(state, hwnd, u16::from(b'2'), true, false);
            assert_eq!(current(), Some(style), "{ext}: restored after the restart: {}", notice());
            let copy = scratch.path().join(format!("declared-copy.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(copy).unwrap();
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(style), "{ext}");
            assert_eq!(reader.paragraph(saved, paragraph), Ok("합성🙂 원문"), "{ext}");
            assert_eq!(std::fs::read(&json).unwrap(), gallery, "{ext}: the profile is not rewritten");
            println!("N013 {ext}: the gallery import bound the declared number, refused an unknown one and restored it after a save");
        }
    });
}
