use super::*;
use super::super::{MenuCommand, Window, on_test_desktop, window_body_font::tests::{drive_single_item_popup, send_command}};
use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};
use jueony_editor_native::view_preferences::{CommonSnippet, ViewPreferencesStore};
use crate::common_snippet_dialog as snippet_dialog;
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use std::path::PathBuf;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState},
    WindowsAndMessaging::{GetDlgItemTextW, GetLastActivePopup, IDCANCEL, IDOK, KillTimer, MSG, SW_SHOWNOACTIVATE,
        SendMessageW, SetTimer, ShowWindow, WM_COMMAND},
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const NEXT: Paragraph = Paragraph { index: 1, ..BODY };
const TEXT: &str = "앞한🙂끝";
const PASTE: &str = "새📝";
const MULTILINE: &str = "새📝\r\n줄";

struct Registration {
    name: &'static str,
    cancel: bool,
    peer: Option<std::path::PathBuf>,
}

enum RevisionAction {
    Save { name: &'static str, body: &'static str, peer: Option<PathBuf> },
    Delete { approve: bool },
}

struct Revision {
    original: (&'static str, &'static str),
    action: RevisionAction,
}

thread_local! {
    static RESPONSE: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
    static SOURCE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
    static ACTIVE: std::cell::Cell<Option<*const WindowState>> = const { std::cell::Cell::new(None) };
    static REGISTRATION: std::cell::RefCell<Option<Registration>> = const { std::cell::RefCell::new(None) };
    static REVISION: std::cell::RefCell<Option<Revision>> = const { std::cell::RefCell::new(None) };
    static DELETE_RESPONSE: std::cell::Cell<Option<(HWND, bool)>> = const { std::cell::Cell::new(None) };
    static BACKUP_REVIEW: std::cell::RefCell<Option<(bool, Option<PathBuf>)>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn choose(owner: HWND, _: u32, timer: usize, _: u32) {
    let dialog = unsafe { GetLastActivePopup(owner) };
    if dialog == owner || dialog.0.is_null() { return; }
    unsafe { let _ = KillTimer(Some(owner), timer); }
    let mut units = [0u16; 64];
    let count = unsafe { GetDlgItemTextW(dialog, 610, &mut units) } as usize;
    let response = RESPONSE.take();
    assert_eq!(String::from_utf16(&units[..count]).unwrap(), if response == "multiline" { MULTILINE } else { PASTE });
    if response == "stale-source" {
        std::fs::write(SOURCE.take().unwrap(), b"external change").unwrap();
    }
    if response == "stale-selection" {
        let active = ACTIVE.get().unwrap();
        unsafe { &*active }.preview.borrow_mut().move_horizontal(super::super::Direction::Left, false);
    }
    if response == "stale-tab" {
        let active = ACTIVE.get().unwrap();
        unsafe { &*active }.change_tab_during_test_prompt(owner);
    }
    let button = if response == "cancel" { IDCANCEL } else { IDOK };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

unsafe extern "system" fn answer_registration(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetDlgItem, GetWindow, SetDlgItemTextW};
    let dialog = unsafe { GetLastActivePopup(owner) };
    if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner)
        || unsafe { GetDlgItem(Some(dialog), 610) }.is_err()
    { return; }
    let Some(registration) = REGISTRATION.take() else { return };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let name: Vec<_> = registration.name.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(dialog, 610, windows::core::PCWSTR(name.as_ptr())) }.unwrap();
    if let Some(peer) = registration.peer {
        let store = ViewPreferencesStore::open(&peer).unwrap();
        store.register_common_snippet(&store.load_common_snippets().unwrap(), CommonSnippet::new("동시 항목", "별도 문구").unwrap()).unwrap();
    }
    let button = if registration.cancel { IDCANCEL } else { IDOK };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

fn native_text(window: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextLengthW, GetWindowTextW};
    let mut units = vec![0; unsafe { GetWindowTextLengthW(window) }.max(0) as usize + 1];
    let read = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
    String::from_utf16(&units[..read]).unwrap()
}

unsafe extern "system" fn answer_snippet_revision(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::GetFocus,
        WindowsAndMessaging::{GW_OWNER, GetDlgItem, GetWindow, SetDlgItemTextW},
    };
    let dialog = unsafe { GetLastActivePopup(owner) };
    if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner)
        || native_text(dialog) != snippet_dialog::TITLE
    { return; }
    let Some(revision) = REVISION.take() else { return };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let field = |id| unsafe { GetDlgItem(Some(dialog), id) }.unwrap();
    let name_field = field(i32::from(snippet_dialog::NAME));
    let text_field = field(i32::from(snippet_dialog::TEXT));
    assert_eq!(unsafe { GetFocus() }, name_field);
    assert_eq!(native_text(name_field), revision.original.0);
    assert_eq!(native_text(text_field).replace("\r\n", "\n"), revision.original.1);
    let press = |id| unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(id as usize)), Some(LPARAM(field(id).0 as isize))) };
    match revision.action {
        RevisionAction::Save { name, body, peer } => {
            for (id, value) in [(snippet_dialog::NAME, name), (snippet_dialog::TEXT, body)] {
                let units: Vec<_> = value.encode_utf16().chain([0]).collect();
                unsafe { SetDlgItemTextW(dialog, i32::from(id), windows::core::PCWSTR(units.as_ptr())) }.unwrap();
            }
            if let Some(peer) = peer {
                let store = ViewPreferencesStore::open(&peer).unwrap();
                store.register_common_snippet(&store.load_common_snippets().unwrap(), CommonSnippet::new("편집 중 추가", "다른 문구").unwrap()).unwrap();
            }
            press(IDOK.0);
        }
        RevisionAction::Delete { approve } => {
            DELETE_RESPONSE.set(Some((dialog, approve)));
            let response = unsafe { SetTimer(Some(owner), 0x627, 25, Some(answer_snippet_delete)) };
            assert_ne!(response, 0);
            press(i32::from(snippet_dialog::DELETE));
            let _ = unsafe { KillTimer(Some(owner), response) };
            assert!(DELETE_RESPONSE.take().is_none());
            if !approve { press(IDCANCEL.0); }
        }
    }
}

unsafe extern "system" fn answer_snippet_delete(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::GetFocus,
        WindowsAndMessaging::{GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetWindow, IDNO, IDYES},
    };
    let Some((editor, approve)) = DELETE_RESPONSE.get() else { return };
    let Ok(confirm) = (unsafe { GetWindow(editor, GW_ENABLEDPOPUP) }) else { return };
    if confirm == editor || unsafe { GetWindow(confirm, GW_OWNER) }.ok() != Some(editor) { return; }
    let _ = unsafe { KillTimer(Some(owner), timer) };
    DELETE_RESPONSE.set(None);
    assert_eq!(native_text(confirm), snippet_dialog::DELETE_TITLE);
    assert_eq!(unsafe { GetFocus() }, unsafe { GetDlgItem(Some(confirm), IDNO.0) }.unwrap());
    let answer = if approve { IDYES } else { IDNO };
    let button = unsafe { GetDlgItem(Some(confirm), answer.0) }.unwrap();
    unsafe { SendMessageW(confirm, WM_COMMAND, Some(WPARAM(answer.0 as usize)), Some(LPARAM(button.0 as isize))); }
}

fn drive_snippet_popup(window: &Window, command: MenuCommand, select: bool, stage: &str) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, SetActiveWindow, SetFocus};

    let hwnd = window.hwnd;
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    assert_eq!(unsafe { GetActiveWindow() }, hwnd, "{stage}: snippet popup owner must be active");
    assert_eq!(unsafe { GetFocus() }, hwnd, "{stage}: focus must return from the preceding modal or menu");
    assert!(window.state.body_font_popup_anchor(hwnd).is_some(), "{stage}: snippet popup needs a canvas anchor");
    println!("{stage}: opening snippet popup");
    drive_single_item_popup(hwnd, select, None, || send_command(hwnd, command));
}

fn exercise_common_snippets(window: &Window, scratch: &std::path::Path, format: DocumentFormat, ext: &str, bytes: &[u8]) {
    let (state, hwnd) = (&window.state, window.hwnd);
    let profile_root = scratch.join(format!("snippets-{ext}"));
    std::fs::create_dir(&profile_root).unwrap();
    let profile = ProfileDirectory::from_local_app_data(&profile_root, ProfileArea::ViewPreferences).unwrap();
    let directory = profile.ensure().unwrap();
    let store = ViewPreferencesStore::open(&directory).unwrap();
    state.load_view_profile(profile);
    let input = scratch.join(format!("snippet-source.{ext}"));
    std::fs::write(&input, bytes).unwrap();
    assert!(state.create_document_tab(hwnd, Some(input.clone())));
    let select = |text| {
        let mut preview = state.preview.borrow_mut();
        preview.find_body(text, crate::find_dialog::FindDirection::Backward).unwrap();
        state.sync_active_tsf(&mut preview);
    };
    select("한🙂");
    let before = state.preview.borrow().document_version();
    let register = |name, cancel, peer| {
        REGISTRATION.set(Some(Registration { name, cancel, peer }));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x625, 25, Some(answer_registration)) }, 0);
        send_command(hwnd, MenuCommand::RegisterCommonSnippet);
        let _ = unsafe { KillTimer(Some(hwnd), 0x625) };
        assert!(REGISTRATION.take().is_none(), "{ext}: the owned registration dialog did not open");
        assert_eq!(state.preview.borrow().document_version(), before);
    };
    register("문구e\u{301}", true, None);
    let path = directory.join("common-snippets.json");
    assert!(!path.exists());
    register("문구e\u{301}", false, None);
    let saved = std::fs::read(&path).unwrap();
    let stored = ViewPreferencesStore::open(&directory).unwrap().load_common_snippets().unwrap();
    let [first] = stored.snippets() else { panic!("{ext}: exactly one saved snippet") };
    assert_eq!((first.name(), first.text()), ("문구é", "한🙂"));
    register("문구é", false, None);
    assert_eq!(state.preview.borrow().notice(), Some("같은 이름의 상용구가 있습니다."));
    assert_eq!(std::fs::read(&path).unwrap(), saved);

    select("끝");
    drive_snippet_popup(window, MenuCommand::InsertCommonSnippet, false, &format!("{ext} cancel insertion"));
    assert_eq!(state.preview.borrow().document_version(), before);
    drive_snippet_popup(window, MenuCommand::InsertCommonSnippet, true, &format!("{ext} accept insertion"));
    assert_eq!(state.preview.borrow().document_version().revision, before.revision + 1);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "앞한🙂한🙂");
    let output = scratch.join(format!("snippet-inserted.{ext}"));
    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let mut reopened = open();
    let result = reopened.open_file(output).unwrap();
    assert_eq!(reopened.paragraph(result, BODY), Ok("앞한🙂한🙂"));
    assert_eq!(reopened.paragraph(result, NEXT), Ok("이웃"));
    assert_eq!(state.preview.borrow().preferred_format(), format);
    send_command(hwnd, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, TEXT);
    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&input).unwrap(), bytes);
    assert_eq!(std::fs::read(&path).unwrap(), saved);

    select("한🙂");
    let version = state.preview.borrow().document_version();
    REGISTRATION.set(Some(Registration { name: "변경 중 등록", cancel: false, peer: Some(directory.clone()) }));
    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x625, 25, Some(answer_registration)) }, 0);
    send_command(hwnd, MenuCommand::RegisterCommonSnippet);
    let _ = unsafe { KillTimer(Some(hwnd), 0x625) };
    assert!(REGISTRATION.take().is_none());
    assert_eq!(state.preview.borrow().document_version(), version);
    assert!(state.preview.borrow().notice().unwrap_or_default().contains("다시 확인"));
    let current = store.load_common_snippets().unwrap();
    assert_eq!(current.snippets().iter().map(CommonSnippet::name).collect::<Vec<_>>(), ["문구é", "동시 항목"]);
    if format == DocumentFormat::Hwp {
        exercise_snippet_management(window, &directory, &path, scratch);
        exercise_common_snippet_exchange(window, scratch, &store);
        assert_eq!(std::fs::read(input).unwrap(), bytes);
    }
}

fn exercise_snippet_management(window: &Window, directory: &std::path::Path, path: &std::path::Path, scratch: &std::path::Path) {
    let (state, hwnd) = (&window.state, window.hwnd);
    let store = ViewPreferencesStore::open(directory).unwrap();
    let manage = |original, action, stage| {
        let before = state.preview.borrow().document_version();
        REVISION.set(Some(Revision { original, action }));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x626, 25, Some(answer_snippet_revision)) }, 0);
        drive_snippet_popup(window, MenuCommand::ManageCommonSnippets, true, stage);
        let _ = unsafe { KillTimer(Some(hwnd), 0x626) };
        assert!(REVISION.take().is_none(), "the picked snippet did not open its own edit dialog");
        assert_eq!(state.preview.borrow().document_version(), before);
    };
    let before = std::fs::read(path).unwrap();
    manage(("동시 항목", "별도 문구"), RevisionAction::Save { name: "문구e\u{301}", body: "중복", peer: None }, "hwp duplicate name");
    assert_eq!(state.preview.borrow().notice(), Some("같은 이름의 상용구가 있습니다."));
    assert_eq!(std::fs::read(path).unwrap(), before);
    manage(("동시 항목", "별도 문구"), RevisionAction::Save { name: "수정한 이름", body: "고친🙂\r\n뒷줄", peer: None }, "hwp rename and edit");
    let edited = ViewPreferencesStore::open(directory).unwrap().load_common_snippets().unwrap();
    let [sibling, updated] = edited.snippets() else { panic!("two exact snippets after editing") };
    assert_eq!((sibling.name(), sibling.text()), ("문구é", "한🙂"));
    assert_eq!((updated.name(), updated.text()), ("수정한 이름", "고친🙂\n뒷줄"));

    {
        let mut preview = state.preview.borrow_mut();
        preview.find_body("끝", crate::find_dialog::FindDirection::Backward).unwrap();
        state.sync_active_tsf(&mut preview);
    }
    let prior = state.preview.borrow().document_version();
    drive_snippet_popup(window, MenuCommand::InsertCommonSnippet, true, "hwp revised multiline insertion");
    assert_eq!(state.preview.borrow().document_version().revision, prior.revision + 1);
    let path_saved = scratch.join("snippet-multiline.hwp");
    state.preview.borrow_mut().save_new_file(path_saved.clone()).unwrap();
    let mut editor = open();
    let reopened = editor.open_file(path_saved).unwrap();
    assert_eq!(editor.paragraph(reopened, BODY), Ok("앞한🙂고친🙂"));
    assert_eq!(editor.paragraph(reopened, NEXT), Ok("뒷줄"));
    assert_eq!(editor.paragraph(reopened, Paragraph { index: 2, ..BODY }), Ok("이웃"));
    send_command(hwnd, MenuCommand::Undo);
    // Undo keeps the caret's paragraph index when it still exists. Compare the restored document.
    assert_eq!(state.preview.borrow().document_version().revision, prior.revision + 2);
    let undone = state.preview.borrow().serialize_for_page_approval_test(DocumentFormat::Hwp);
    let restored = editor.open_document(&undone).unwrap();
    assert_eq!(editor.paragraph(restored, BODY), Ok(TEXT));
    assert_eq!(editor.paragraph(restored, NEXT), Ok("이웃"));
    assert!(editor.paragraph(restored, Paragraph { index: 2, ..BODY }).is_err());
    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));

    let before_delete = std::fs::read(path).unwrap();
    let target = ("수정한 이름", "고친🙂\n뒷줄");
    manage(target, RevisionAction::Delete { approve: false }, "hwp cancel deletion");
    assert_eq!(std::fs::read(path).unwrap(), before_delete);
    manage(target, RevisionAction::Delete { approve: true }, "hwp approve deletion");
    assert_eq!(store.load_common_snippets().unwrap().snippets(), [sibling.clone()]);
    manage(("문구é", "한🙂"), RevisionAction::Save { name: "낡은 편집", body: "낡은 본문", peer: Some(directory.to_owned()) }, "hwp concurrent revision");
    assert_eq!(state.preview.borrow().notice(), Some("상용구 목록이 바뀌었습니다. 목록을 다시 확인하세요."));
    assert_eq!(store.load_common_snippets().unwrap().snippets(), [sibling.clone(), CommonSnippet::new("편집 중 추가", "다른 문구").unwrap()]);
}

unsafe extern "system" fn answer_snippet_backup_review(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::GetFocus,
        WindowsAndMessaging::{GW_OWNER, GetDlgItem, GetWindow},
    };

    let review = unsafe { GetLastActivePopup(owner) };
    if review == owner || unsafe { GetWindow(review, GW_OWNER) }.ok() != Some(owner)
        || native_text(review) != crate::model_dialog::COMMON_SNIPPETS_IMPORT_TITLE
    {
        return;
    }
    let Some((approve, peer)) = BACKUP_REVIEW.take() else { return };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let control = |id| unsafe { GetDlgItem(Some(review), id) }.unwrap();
    assert_eq!(unsafe { GetFocus() }, control(IDCANCEL.0));
    assert!(native_text(control(108)).contains("동일한 상용구 1개"));
    assert_eq!(native_text(control(109)), "편집 중 추가\r\n\r\n다른🙂 문구\r\n다음 줄");
    if let Some(directory) = peer {
        let store = ViewPreferencesStore::open(&directory).unwrap();
        let current = store.load_common_snippets().unwrap();
        store.register_common_snippet(&current, CommonSnippet::new("다른 창", "별도 입력").unwrap()).unwrap();
    }
    let button = if approve { IDOK } else { IDCANCEL };
    unsafe { SendMessageW(review, WM_COMMAND, Some(WPARAM(button.0 as usize)), Some(LPARAM(control(button.0).0 as isize))); }
}

fn exercise_common_snippet_exchange(window: &Window, scratch: &std::path::Path, source: &ViewPreferencesStore) {
    use crate::file_dialog::VIEW_BACKUP_REQUEST;
    use jueony_editor_native::view_preferences::ViewPreferencesError;

    let (state, hwnd) = (&window.state, window.hwnd);
    let current = || {
        let preview = state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (state.active_document_tab(), snapshot.version, snapshot.caret, snapshot.anchor, snapshot.text.to_owned())
    };
    let transfer = |command, path: &std::path::Path, cancel| {
        println!("hwp snippet transfer {} {}, cancel={cancel}", command as u16, path.file_name().unwrap().to_string_lossy());
        VIEW_BACKUP_REQUEST.set(Some((path.to_owned(), cancel)));
        send_command(hwnd, command);
        assert!(VIEW_BACKUP_REQUEST.take().is_none(), "the owned JSON picker did not open");
    };

    let addition = CommonSnippet::new("편집 중 추가", "다른🙂 문구\n다음 줄").unwrap();
    source.revise_common_snippet(&source.load_common_snippets().unwrap(), addition.name(), Some(addition.clone())).unwrap();
    let baseline = source.load_common_snippets().unwrap();
    let backup = scratch.join("common-snippets.json");
    let before = current();
    transfer(MenuCommand::ExportCommonSnippets, &backup, true);
    assert!(!backup.exists());
    transfer(MenuCommand::ExportCommonSnippets, &backup, false);
    let bytes = std::fs::read(&backup).unwrap();
    assert_eq!(bytes, source.export_common_snippets(&baseline).unwrap());
    let archive: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(archive["format"], "jueony-common-snippets");
    assert_eq!(archive["version"], 1);

    let existing = scratch.join("existing-snippet-backup.json");
    std::fs::write(&existing, b"keep").unwrap();
    transfer(MenuCommand::ExportCommonSnippets, &existing, false);
    assert_eq!(std::fs::read(&existing).unwrap(), b"keep");

    let target = scratch.join("snippet-receiving-profile");
    std::fs::create_dir(&target).unwrap();
    let profile = ProfileDirectory::from_local_app_data(&target, ProfileArea::ViewPreferences).unwrap();
    let directory = profile.ensure().unwrap();
    let target = ViewPreferencesStore::open(&directory).unwrap();
    state.load_view_profile(profile);
    let shared = CommonSnippet::new("문구é", "한🙂").unwrap();
    let unrelated = CommonSnippet::new("내 상용구", "보존").unwrap();
    for item in [&shared, &unrelated] {
        target.register_common_snippet(&target.load_common_snippets().unwrap(), item.clone()).unwrap();
    }
    let store_path = directory.join("common-snippets.json");
    let original = std::fs::read(&store_path).unwrap();

    let mut conflict = archive;
    conflict["snippets"][0]["text"] = serde_json::Value::from("달라진 본문");
    std::fs::write(&existing, serde_json::to_vec(&conflict).unwrap()).unwrap();
    transfer(MenuCommand::ImportCommonSnippets, &existing, false);
    assert_eq!(state.preview.borrow().notice(), Some("이름이 같고 내용이 다른 상용구가 있습니다."));
    assert_eq!(std::fs::read(&store_path).unwrap(), original);
    conflict["version"] = serde_json::Value::from(2);
    assert!(matches!(target.preview_common_snippet_import(target.load_common_snippets().unwrap(),
        &serde_json::to_vec(&conflict).unwrap()), Err(ViewPreferencesError::UnsupportedSchema(2))));
    transfer(MenuCommand::ImportCommonSnippets, &backup, true);
    assert_eq!(std::fs::read(&store_path).unwrap(), original);

    let review = |approve, peer| {
        BACKUP_REVIEW.set(Some((approve, peer)));
        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x628, 25, Some(answer_snippet_backup_review)) }, 0);
        transfer(MenuCommand::ImportCommonSnippets, &backup, false);
        let _ = unsafe { KillTimer(Some(hwnd), 0x628) };
        assert!(BACKUP_REVIEW.take().is_none(), "the imported snippets did not open their owned approval");
    };
    review(false, None);
    assert_eq!(std::fs::read(&store_path).unwrap(), original);
    review(true, Some(directory.clone()));
    assert_eq!(state.preview.borrow().notice(), Some("상용구 목록이 바뀌었습니다. 목록을 다시 확인하세요."));
    let sibling = CommonSnippet::new("다른 창", "별도 입력").unwrap();
    assert_eq!(target.load_common_snippets().unwrap().snippets(), [shared.clone(), unrelated.clone(), sibling.clone()]);
    review(true, None);
    assert_eq!(ViewPreferencesStore::open(&directory).unwrap().load_common_snippets().unwrap().snippets(),
        [shared, unrelated, sibling, addition]);
    let published = std::fs::read(&store_path).unwrap();
    transfer(MenuCommand::ImportCommonSnippets, &backup, false);
    assert_eq!(state.preview.borrow().notice(), Some("추가할 새 상용구가 없습니다."));
    assert_eq!(std::fs::read(&store_path).unwrap(), published);
    assert_eq!(std::fs::read(backup).unwrap(), bytes);
    assert!(source.common_snippets_are_current(&baseline).unwrap());
    assert_eq!(current(), before);
}

fn chord(window: &Window, alt: bool, altgr: bool, repeat: bool) {
    let mut saved = [0; 256];
    unsafe { GetKeyboardState(&mut saved).unwrap() };
    let mut keys = saved;
    for (key, down) in [(VK_CONTROL, true), (VK_MENU, alt), (VK_RMENU, altgr), (VK_SHIFT, false)] {
        keys[usize::from(key.0)] = if down { 0x80 } else { 0 };
    }
    let message = MSG {
        hwnd: window.hwnd,
        message: if alt && !altgr { WM_SYSKEYDOWN } else { WM_KEYDOWN },
        wParam: WPARAM(VK_V.0.into()),
        lParam: LPARAM(1 | (isize::from(alt) << 29) | (isize::from(repeat) << 30)),
        ..Default::default()
    };
    unsafe { SetKeyboardState(&keys).unwrap() };
    window.dispatch_message(&message);
    unsafe { SetKeyboardState(&saved).unwrap() };
}

#[test]
fn g110_paste_choice_uses_only_synthetic_unicode_and_revalidates_target() {
    on_test_desktop("G110PasteChoice", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: BODY, byte: 0 };
        let source = seed.paste_body(blank, at, at, &format!("{TEXT}\n이웃")).unwrap().version;
        let version = || state.preview.borrow().text_snapshot().unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            for case in ["cancel", "stale-selection", "stale-tab", "stale-source", "altgr", "ime", "locked", "repeat", "apply", "multiline", "ordinary"] {
                let input = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(input.clone())));
                {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("한🙂", crate::find_dialog::FindDirection::Backward).unwrap();
                    state.sync_active_tsf(&mut preview);
                }
                let before = version();
                let tab = state.active_document_tab();
                let selection = || state.preview.borrow().text_snapshot().map(|snapshot| (snapshot.caret, snapshot.anchor)).unwrap();
                let reverse = selection();
                assert_eq!(reverse, ("앞".len(), Some("앞한🙂".len())));
                let content = if case == "multiline" { MULTILINE } else { PASTE };
                SYNTHETIC_PASTE_CHOICE.set(Some(Ok(Some(content.into()))));
                state.scripted_paste.set(Some("일반"));
                match case {
                    "altgr" => chord(&window, true, true, false),
                    "repeat" => chord(&window, true, false, true),
                    "ime" => {
                        let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                        assert!(service.start().unwrap());
                        chord(&window, true, false, false);
                        assert!(state.tsf_is_composing());
                        service.end().unwrap();
                        state.tsf_update(hwnd);
                    }
                    "locked" => {
                        state.file_prompt.set(true);
                        chord(&window, true, false, false);
                        state.file_prompt.set(false);
                    }
                    "ordinary" => chord(&window, false, false, false),
                    _ => {
                        RESPONSE.set(case);
                        SOURCE.replace(Some(input.clone()));
                        ACTIVE.set(Some(&**state as *const WindowState));
                        let timer = unsafe { SetTimer(Some(hwnd), 158, 25, Some(choose)) };
                        assert_ne!(timer, 0);
                        chord(&window, true, false, false);
                        unsafe { let _ = KillTimer(Some(hwnd), timer); }
                        ACTIVE.set(None);
                        SOURCE.take();
                        assert_eq!(RESPONSE.take(), "");
                    }
                }
                state.scripted_paste.set(None);
                let synthetic = SYNTHETIC_PASTE_CHOICE.take();
                if matches!(case, "altgr" | "repeat" | "ime" | "locked" | "ordinary") {
                    assert_eq!(synthetic, Some(Ok(Some(PASTE.into()))));
                } else {
                    assert!(synthetic.is_none());
                }
                if matches!(case, "apply" | "ordinary" | "multiline") {
                    assert_eq!(version().revision, before.revision + 1);
                    let expected = match case {
                        "apply" => "앞새📝끝",
                        "multiline" => "앞새📝",
                        _ => "앞일반끝",
                    };
                    for (label, body) in [("saved", expected), ("undo", TEXT)] {
                        if label == "undo" { send_command(hwnd, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{case}-{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut reopened = open();
                        let saved = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.paragraph(saved, BODY), Ok(body));
                        if case == "multiline" && label == "saved" {
                            assert_eq!(reopened.paragraph(saved, NEXT), Ok("줄끝"));
                            assert_eq!(reopened.paragraph(saved, Paragraph { index: 2, ..BODY }), Ok("이웃"));
                        } else {
                            assert_eq!(reopened.paragraph(saved, NEXT), Ok("이웃"));
                        }
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if case != "stale-tab" {
                    assert_eq!(version(), before);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, TEXT);
                    if case != "stale-selection" { assert_eq!(selection(), reverse); }
                } else {
                    assert_ne!(state.active_document_tab(), tab);
                    assert_eq!(version().revision, 0);
                }
                if case == "stale-source" {
                    assert_eq!(std::fs::read(input).unwrap(), b"external change");
                } else {
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }
                println!("{ext} {case}: verified");
            }
            exercise_common_snippets(&window, scratch.path(), format, ext, &bytes);
        }
    });
}
