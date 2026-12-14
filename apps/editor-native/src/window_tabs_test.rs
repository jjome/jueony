use super::*;

#[path = "window_protected_open_test.rs"]
mod window_protected_open_test;

#[path = "window_body_draft_test.rs"]
mod window_body_draft_test;

#[path = "window_read_focus_test.rs"]
mod window_read_focus_test;

type DocxApproval = fn(&std::path::Path, &std::path::Path, &str) -> bool;
thread_local! {
    pub(super) static DOCX_APPROVAL: Cell<Option<DocxApproval>> = const { Cell::new(None) };
    static DURING_TSF_ATTACH: Cell<Option<fn(&WindowState, HWND)>> = const { Cell::new(None) };
}

pub(super) fn during_tsf_attach(state: &WindowState, hwnd: HWND) {
    if let Some(hook) = DURING_TSF_ATTACH.take() {
        hook(state, hwnd);
    }
}

#[test]
fn g091_tsf_attach_revalidates_after_a_reentrant_body_revision() {
    on_worker_desktop("g091_tsf_attach_revalidates_after_a_reentrant_body_revision", || {
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetFocus(Some(hwnd));
            assert_eq!(GetFocus(), hwnd);
        }
        let before = state.preview.borrow().document_version();
        DURING_TSF_ATTACH.set(Some(|state, hwnd| {
            assert!(state.tsf.borrow().is_none());
            assert!(state.preview.try_borrow_mut().unwrap().insert_character('한'));
            state.attach_tsf(hwnd);
            assert!(state.tsf.borrow().is_none(), "reentrant attach did not publish");
        }));
        state.attach_tsf(hwnd);
        let preview = state.preview.borrow();
        assert_ne!(preview.document_version(), before);
        let snapshot = preview.tsf_text_snapshot().unwrap();
        assert_eq!(snapshot.text, "한");
        let session = state.tsf.borrow();
        let session = session.as_ref().unwrap();
        assert!(session.matches_attach_snapshot(snapshot));
        assert!(session.scripted_composition().unwrap().start().unwrap());
    });
}

#[path = "../tests/support/word_fixture.rs"]
mod docx_import_fixture;

pub(super) fn answer_text_import_review(owner: HWND, title: &'static str, accept: bool) -> std::thread::JoinHandle<String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_CHILD, GW_HWNDNEXT, GW_OWNER, GetDlgItem, GetWindow,
        GetWindowThreadProcessId, PostMessageW, SendMessageTimeoutW, SMTO_ABORTIFHUNG,
        WM_COMMAND, WM_GETTEXT,
    };
    windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    struct Probe { owner: HWND, title: &'static str, button: i32, text: Option<String> }
    fn text(hwnd: HWND) -> String {
        let mut buffer = [0_u16; 4096];
        let mut count = 0;
        let read = unsafe { SendMessageTimeoutW(hwnd, WM_GETTEXT, WPARAM(buffer.len()),
            LPARAM(buffer.as_mut_ptr() as isize), SMTO_ABORTIFHUNG, 250, Some(&mut count)) };
        if read.0 == 0 { return String::new(); }
        String::from_utf16_lossy(&buffer[..count])
    }
    unsafe extern "system" fn visit(dialog: HWND, context: LPARAM) -> windows::core::BOOL {
        let probe = unsafe { &mut *(context.0 as *mut Probe) };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(probe.owner)
            || text(dialog) != probe.title {
            return true.into();
        }
        let Ok(button) = (unsafe { GetDlgItem(Some(dialog), probe.button) }) else { return true.into() };
        let mut message = String::new();
        let mut child = unsafe { GetWindow(dialog, GW_CHILD) };
        while let Ok(control) = child {
            message.push_str(&text(control));
            child = unsafe { GetWindow(control, GW_HWNDNEXT) };
        }
        const BM_CLICK: u32 = 0x00f5;
        if unsafe { PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0)) }.is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(100));
            // A button on an inactive desktop can ignore BM_CLICK.
            if unsafe { GetDlgItem(Some(dialog), probe.button) }.ok() == Some(button) {
                let _ = unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(probe.button as usize), LPARAM(button.0 as isize)) };
            }
            probe.text = Some(message);
            return false.into();
        }
        true.into()
    }
    let owner_thread = unsafe { GetWindowThreadProcessId(owner, None) };
    let desktop = unsafe { GetThreadDesktop(owner_thread) }.0.addr();
    let owner = owner.0.addr();
    std::thread::spawn(move || {
        let mut probe = Probe { owner: HWND(owner as _), title, button: if accept { IDYES.0 } else { IDNO.0 }, text: None };
        if unsafe { SetThreadDesktop(HANDLE(desktop as _)) }.as_bool() {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while std::time::Instant::now() < deadline {
                let _ = unsafe { EnumThreadWindows(owner_thread, Some(visit), LPARAM((&raw mut probe) as isize)) };
                if let Some(text) = probe.text.take() { return text; }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
        eprintln!("The isolated import review child could not answer its owned HWND: {title}");
        std::process::exit(1);
    })
}

#[test]
fn docx_import_shell_selection_approval_and_file_races() {
    use crate::file_dialog::modal_test::{DOCX_SOURCE_REQUEST, FORM_SAVE_REQUEST};
    use jueony_editor_native::{DocumentFormat, Paragraph};

    fn docx() -> Vec<u8> {
        docx_import_fixture::package(&docx_import_fixture::XML.replace("<w:tab/>", "").replace("<w:br/>", ""))
    }

    fn changed_docx() -> Vec<u8> {
        let xml = docx_import_fixture::XML.replace("<w:tab/>", "").replace("<w:br/>", "").replace("예산", "수정");
        docx_import_fixture::package(&xml)
    }

    on_worker_desktop("docx_import_shell_selection_approval_and_file_races", || {
        let profile = tempfile::tempdir().unwrap();
        let source = profile.path().join("source.docx");
        let target = profile.path().join("copy.hwpx");
        let initial = profile.path().join("initial.hwpx");
        let bytes = docx();
        std::fs::write(&source, &bytes).unwrap();
        let mut seed = jueony_editor_native::open();
        let empty = seed.create_document().unwrap();
        seed.save_new_file(empty, initial.clone()).unwrap();
        let initial_bytes = std::fs::read(&initial).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.load_view_profile(ProfileDirectory::from_local_app_data(profile.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(hwnd).unwrap();
        state.open_document_path(hwnd, initial.clone());
        let view = ViewPreferences::Percent(jueony_editor_native::view_preferences::ZoomPercent::new(175).unwrap());
        state.view.set(View::from_preference(view));
        let active = state.active_document_tab().unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let choose = |cancel, approval: Option<DocxApproval>| {
            DOCX_SOURCE_REQUEST.set(Some((source.clone(), cancel)));
            if !cancel { FORM_SAVE_REQUEST.set(Some((target.clone(), false))); }
            DOCX_APPROVAL.set(approval);
            command(hwnd, MenuCommand::ImportDocxCopy);
            assert!(DOCX_SOURCE_REQUEST.take().is_none());
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert!(DOCX_APPROVAL.take().is_none());
        };
        choose(true, None);
        assert!(!target.exists());
        let reject = answer_text_import_review(hwnd, "Word 텍스트 사본 검토", false);
        choose(false, None);
        let review = reject.join().unwrap();
        assert!(review.contains("원본 SHA-256"));
        assert!(review.contains("table structure"));
        assert!(review.contains("styles, fonts"));
        assert!(review.contains("embedded objects"));
        assert!(review.contains("tracked changes"));
        assert!(!target.exists());
        assert_eq!(state.active_document_tab(), Some(active));
        assert_eq!(state.preview.borrow().file_path(), Some(initial.as_path()));
        assert_eq!(state.view.get().preference(), view);
        choose(false, Some(|source, _, _| {
            std::fs::write(source, changed_docx()).unwrap();
            true
        }));
        assert!(!target.exists());
        assert_eq!(std::fs::read(&source).unwrap(), changed_docx());
        assert!(state.preview.borrow().notice().unwrap().contains("원본이 변경"));
        std::fs::write(&source, &bytes).unwrap();
        choose(false, Some(|_, target, _| {
            std::fs::write(target, b"external target").unwrap();
            true
        }));
        assert_eq!(std::fs::read(&target).unwrap(), b"external target");
        assert!(state.preview.borrow().notice().unwrap().contains("같은 이름"));
        assert_eq!(state.active_document_tab(), Some(active));
        std::fs::remove_file(&target).unwrap();

        let accept = answer_text_import_review(hwnd, "Word 텍스트 사본 검토", true);
        choose(false, None);
        assert_eq!(accept.join().unwrap(), review);
        assert_ne!(state.active_document_tab(), Some(active));
        assert_eq!(state.preview.borrow().file_path(), Some(target.as_path()));
        assert_eq!(state.preview.borrow().preferred_format(), DocumentFormat::Hwpx);
        let mut reader = jueony_editor_native::open();
        let reopened = reader.open_file(target).unwrap();
        for (index, text) in ["미선택 예산 & 😀", "", "앞 예산 & 😀뒤다음 줄"].into_iter().enumerate() {
            assert_eq!(reader.paragraph(reopened, Paragraph { section: 0, index }), Ok(text));
        }
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        state.cycle_document_tab(hwnd, false);
        assert_eq!(state.active_document_tab(), Some(active));
        assert_eq!(state.preview.borrow().file_path(), Some(initial.as_path()));
        assert_eq!(state.view.get().preference(), view);
        assert_eq!(std::fs::read(initial).unwrap(), initial_bytes);
    });
}

#[test]
fn native_merged_primary_paragraph_replacement_round_trips_both_formats() {
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    on_test_desktop("MergedPrimaryParagraph", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let paragraph = |index| Paragraph { section: 0, index };
        let at = |index| TextPosition { paragraph: paragraph(index), byte: 0 };
        let body = editor.paste_body(blank, at(0), at(0), "\n사이\n").unwrap().version;
        let created = editor.insert_table_with_width(body, at(0), 2, 2, PageLength(24000)).unwrap();
        let separator = (1..=3).find(|&index| editor.paragraph(created.version, paragraph(index)) == Ok("사이")).unwrap();
        let sibling = editor.insert_table_with_width(created.version, at(separator + 1), 1, 1, PageLength(12000)).unwrap();
        let table = created.table;
        let cell = |row, column, paragraph| CellParagraph { table, row, column, paragraph };
        let foreign = CellParagraph { table: sibling.table, ..cell(0, 0, 0) };
        let mut seed = sibling.version;
        for (paragraph, replacement) in [(cell(0, 0, 0), "유지"), (cell(0, 1, 0), "원래"), (cell(1, 0, 0), "원래"), (foreign, "원래")] {
            seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let vertical = editor.open_document(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap()).unwrap();
        let vertical = editor.edit_table_span(vertical, table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
        let seed = editor.edit_table_span(seed, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let unsupported = scratch.path().join(format!("vertical.{ext}"));
            let unsupported_bytes = editor.encode_document(vertical, format).unwrap();
            std::fs::write(&unsupported, &unsupported_bytes).unwrap();
            state.open_document_path(hwnd, unsupported.clone());
            click_table_cell(&window, 0, 0, true);
            // N004: a primary that covers two rows refuses a change that grows its rows.
            let unsupported_version = state.preview.borrow().page_with_version().unwrap().0;
            drive_single_line_dialogs(&window, MenuCommand::EditMergedPrimaryParagraph,
                &[("병합 셀 문단 선택", Some("2"), None), ("병합 셀 문단 교체", Some("가나다라마바사아자차카타파하가나다라마바사아자차카타파하가나다라마바사아자차카타파하"), None)]);
            assert_eq!(state.preview.borrow().notice(), Some("이 문단에 교체 내용을 적용할 수 없습니다."), "{ext}");
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, unsupported_version);
            drive_single_line_dialogs(&window, MenuCommand::EditMergedPrimaryParagraph,
                &[("병합 셀 문단 선택", Some("2"), None), ("병합 셀 문단 교체", Some("교체"), None)]);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision,
                unsupported_version.revision + 1, "{ext}: vertical primary edit");
            let vertical_copy = scratch.path().join(format!("vertical-copy.{ext}"));
            state.preview.borrow_mut().save_new_file(vertical_copy.clone()).unwrap();
            let reopened = editor.open_file(vertical_copy).unwrap();
            assert_eq!(editor.merged_primary_paragraph(reopened, cell(0, 0, 0)), Ok("유지"), "{ext}");
            assert_eq!(editor.merged_primary_paragraph(reopened, cell(0, 0, 1)), Ok("교체"), "{ext}");
            assert_eq!(editor.cell_paragraph(reopened, cell(0, 1, 0)), Ok("원래"), "{ext}");
            assert_eq!(std::fs::read(unsupported).unwrap(), unsupported_bytes);

            let input = scratch.path().join(format!("input.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            click_table_cell(&window, 0, 0, true);
            let selected = state.preview.borrow().selected_merged_cell().unwrap();
            assert_eq!(selected, cell(0, 0, 0));
            assert!(!state.preview.borrow().cell_has_focus());
            let target = CellParagraph { paragraph: 1, ..selected };
            let version = editor.open_file(input.clone()).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            let wrong_table = jueony_editor_native::TableAddress { control: table.control + 1, ..table };
            for (target, original, replacement) in [
                (cell(0, 1, 1), "원래", "교체"),
                (cell(0, 0, 2), "원래", "교체"),
                (cell(1, 0, 0), "원래", "교체"),
                (foreign, "원래", "교체"),
                (CellParagraph { table: wrong_table, ..target }, "원래", "교체"),
                (target, "다름", "교체"),
                (target, "원래", "원래"),
                (target, "원래", "다음\n문단"),
            ] {
                assert!(editor.replace_merged_primary_paragraph(version, target, original, replacement).is_err());
                assert_eq!(editor.encode_document(version, format).unwrap(), before);
            }
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            let menu = MenuCommand::EditMergedPrimaryParagraph;
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let number = "병합 셀 문단 선택";
            let replace = "병합 셀 문단 교체";
            let unchanged = stamp();
            for invalid in ["0", "+1", "1-2", "3"] {
                drive_single_line_dialogs(&window, menu, &[(number, Some(invalid), None)]);
                assert_eq!(stamp(), unchanged);
            }
            drive_single_line_dialogs(&window, menu, &[(number, Some("2"), None), (replace, None, None)]);
            drive_single_line_dialogs(&window, menu, &[(number, Some("2"), None), (replace, Some("원래"), None)]);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(stamp(), unchanged);

            fn select_other_cell(owner: HWND) {
                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                let bounds = state.preview.borrow().page().unwrap().table_cells[0].bounds;
                state.preview.borrow_mut().begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            }
            fn open_other_tab(owner: HWND) {
                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                state.create_document_tab(owner, None);
            }
            for move_target in [select_other_cell as fn(HWND), open_other_tab] {
                click_table_cell(&window, 0, 0, true);
                drive_single_line_dialogs(&window, menu, &[(number, Some("2"), None), (replace, Some("메뉴"), Some(move_target))]);
                assert_eq!(state.preview.borrow().notice(), Some("병합 셀 문단을 선택했을 때의 대상이 변경되었습니다."));
                state.open_document_path(hwnd, input.clone());
                command(hwnd, MenuCommand::Undo);
                assert_eq!(stamp().revision, unchanged.revision);
            }
            click_table_cell(&window, 1, 0, false);
            assert!(!edit_menu_enabled(hwnd, menu));
            command(hwnd, menu);
            click_table_cell(&window, 0, 0, true);
            assert!(edit_menu_enabled(hwnd, menu));
            let ui_before = stamp();
            drive_single_line_dialogs(&window, menu, &[(number, Some("2"), None), (replace, Some("메뉴"), None)]);
            assert_eq!(stamp().revision, ui_before.revision + 1, "{:?}", state.preview.borrow().notice());
            command(hwnd, MenuCommand::Undo);
            let ui_undone = stamp();
            command(hwnd, MenuCommand::Undo);
            assert_eq!(stamp(), ui_undone);
            command(hwnd, MenuCommand::Redo);
            let ui_output = scratch.path().join(format!("menu-output.{ext}"));
            state.preview.borrow_mut().save_new_file(ui_output.clone()).unwrap();
            let ui_saved = editor.open_file(ui_output).unwrap();
            assert_eq!(editor.merged_primary_paragraph(ui_saved, target), Ok("메뉴"));
            assert_eq!(editor.merged_primary_paragraph(ui_saved, selected), Ok("유지"));
            assert_eq!(editor.cell_paragraph(ui_saved, foreign), Ok("원래"));

            let applied = editor.replace_merged_primary_paragraph(version, target, "원래", "교체").unwrap();
            assert_eq!(applied.revision, version.revision + 1);
            assert_eq!(editor.replace_merged_primary_paragraph(version, target, "원래", "교체"), Err(DocumentError::StaleVersion));
            let undone = editor.undo(applied).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            let output = scratch.path().join(format!("output.{ext}"));
            editor.save_new_file(redone, output.clone()).unwrap();
            let reopened = editor.open_file(output.clone()).unwrap();
            assert_eq!(editor.cell_paragraph(reopened, cell(1, 0, 0)), Ok("원래"));
            assert_eq!(editor.cell_paragraph(reopened, foreign), Ok("원래"));
            assert_eq!(editor.paragraph(reopened, paragraph(separator)), Ok("사이"));
            state.open_document_path(hwnd, output);
            let preview = state.preview.borrow();
            let page = preview.page().unwrap();
            let bounds = page.merged_cells[0].bounds;
            let lines: Vec<_> = page.text.iter().filter(|run| {
                let center = run.bounds.y + run.bounds.height / 2.0;
                (bounds.y..bounds.y + bounds.height).contains(&center)
                    && (bounds.x..bounds.x + bounds.width).contains(&run.bounds.x)
            }).map(|run| run.text.as_str()).collect();
            assert_eq!(lines, ["유지", "교체"]);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    });
}
#[path = "window_agent_review_test.rs"]
mod window_agent_review_test;
#[path = "window_table_caption_test.rs"]
mod window_table_caption_test;
pub(super) use window_table_caption_test::on_caption_desktop as on_worker_desktop;
pub(super) use window_table_caption_test::on_current_worker_desktop;
pub(super) use window_table_caption_test::on_ignored_caption_desktop as on_ignored_worker_desktop;

#[path = "window_new_table_flow_test.rs"]
pub(super) mod new_table_flow;
use std::ffi::c_void;
use std::ptr::null;
use std::time::Duration;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationValuePattern, UIA_ValuePatternId};
use windows::Win32::UI::Controls::{TCM_GETCURSEL, TCM_GETITEMRECT, WC_TABCONTROLW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyboardState, SetFocus, SetKeyboardState};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowTextLengthW, GetWindowTextW, IDCANCEL, PM_REMOVE, PeekMessageW,
    SW_SHOWNOACTIVATE, SendMessageW,
};

const CANCEL_TIMER_ID: usize = 112;

#[test]
fn g012_native_file_menu_and_tab_shortcuts_share_the_document_owner() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_T, VK_W};
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemID, GetSubMenu};

    on_worker_desktop("g012_native_file_menu_and_tab_shortcuts_share_the_document_owner", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let source = scratch.path().join("문서.hwpx");
        let bytes = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&source, bytes).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let menu = unsafe { crate::document_menu::document_menu(hwnd) };
        let file = unsafe { GetSubMenu(menu, 0) };
        let count = unsafe { GetMenuItemCount(Some(file)) };
        assert!(count > 0);
        for item in [MenuCommand::NewTab, MenuCommand::CloseTab] {
            assert_eq!((0..count).filter(|&index| unsafe { GetMenuItemID(file, index) } == item as u32).count(), 1);
        }

        state.enable_document_tabs(hwnd).unwrap();
        state.open_document_path(hwnd, source.clone());
        let initial = state.active_document_tab().unwrap();
        let version = state.preview.borrow().document_version();
        let tab_count = || state.tabs.borrow().as_ref().unwrap().session.entries().len();

        state.file_prompt.set(true);
        command(hwnd, MenuCommand::NewTab);
        assert_eq!(tab_count(), 1);
        assert_eq!(state.active_document_tab(), Some(initial));
        state.file_prompt.set(false);

        command(hwnd, MenuCommand::NewTab);
        assert_eq!(tab_count(), 2);
        assert!(state.preview.borrow().file_path().is_none());
        shortcut(state, hwnd, VK_W.0, true, false);
        assert_eq!(tab_count(), 1);
        assert_eq!(state.active_document_tab(), Some(initial));

        // 새 문서 탭 is Ctrl+Alt+T and the menu; Ctrl+T is Hangul's 한 단어 지우기.
        command(hwnd, MenuCommand::NewTab);
        assert_eq!(tab_count(), 2);
        assert!(state.preview.borrow().file_path().is_none());
        command(hwnd, MenuCommand::CloseTab);
        assert_eq!(tab_count(), 1);
        assert_eq!(state.active_document_tab(), Some(initial));
        assert!(state.preview.borrow().is_current_version(version));
        assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

/// G012: the File menu advertises its Ctrl shortcuts, and each advertised key reaches the file
/// command that the same menu item runs. The pairs below are the item's arm in `menu_command`.
#[test]
fn g012_file_menu_shortcut_labels_reach_the_file_commands_of_their_items() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_N, VK_P, VK_S, VK_T, VK_W};
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuStringW, MF_BYCOMMAND};

    on_worker_desktop("g012_file_menu_shortcut_labels_reach_the_file_commands_of_their_items", || {
        let window = Window::create().unwrap();
        let menu = unsafe { crate::document_menu::document_menu(window.hwnd) };
        let label = |command: MenuCommand| {
            let mut units = [0u16; 256];
            let count = unsafe { GetMenuStringW(menu, command as u32, Some(&mut units), MF_BYCOMMAND) };
            assert!(count > 0, "{command:?} is installed in the menu bar");
            String::from_utf16_lossy(&units[..count as usize])
        };
        for (command, shortcut, key, shift, expected) in [
            (MenuCommand::New, "Ctrl+N", VK_N.0, false, FileCommand::New),
            (MenuCommand::CloseTab, "Ctrl+W", VK_W.0, false, FileCommand::CloseTab),
            (MenuCommand::Save, "Ctrl+S", VK_S.0, false, FileCommand::Save),
            (MenuCommand::SaveAs, "Ctrl+Shift+S", VK_S.0, true, FileCommand::SaveNew),
            (MenuCommand::Print, "Ctrl+P", VK_P.0, false, FileCommand::Print(NUpMode::One)),
        ] {
            let text = label(command);
            let keys = text.split_once('\t').map(|(_, keys)| keys).unwrap_or_default();
            assert!(keys.split(" / ").any(|advertised| advertised == shortcut),
                "{command:?}: the label {text:?} advertises {shortcut}");
            assert_eq!(file_shortcut(key, true, shift), Some(expected), "{shortcut}");
            assert_eq!(file_shortcut(key, false, shift), None, "{shortcut} without Ctrl");
        }
        // 새 문서 탭 is Hangul's Ctrl+Alt+T; Ctrl+T is 한 단어 지우기.
        assert!(label(MenuCommand::NewTab).ends_with("\tCtrl+Alt+T"));
        assert_eq!(file_shortcut(VK_T.0, true, false), None);
    });
}

/// G018: with the caret in body text and no table cell, the table structure commands are greyed
/// in the Edit menu. Sent anyway, each shows the refusal of its own target check, the document
/// keeps its version and Undo stays unavailable, so nothing reads as a successful edit.
#[test]
fn g018_table_commands_without_a_cell_are_greyed_and_refused_without_a_change() {
    use crate::file_dialog::modal_test::ModalWatchdog;

    on_worker_desktop("g018_table_commands_without_a_cell_are_greyed_and_refused_without_a_change", || {
        let window = Window::create().unwrap();
        let (state, hwnd) = (&window.state, window.hwnd);
        // A dialog nothing answers for 20 s is cancelled and reported instead of hanging the run.
        let _watchdog = ModalWatchdog::start(hwnd, || "G018 refused table command steps".to_owned());
        state.preview.borrow_mut().new_document().unwrap();
        let version = state.preview.borrow().document_version();
        assert!(!edit_menu_enabled(hwnd, MenuCommand::Undo));
        for (menu, refusal) in [
            (MenuCommand::MergeTableCells, "편집할 셀 또는 병합 범위를 선택하세요."),
            (MenuCommand::SplitTableCell, "편집할 셀 또는 병합 범위를 선택하세요."),
            (MenuCommand::DeleteTableRow, "삭제할 일반 본문 표의 셀 하나를 선택하세요."),
            (MenuCommand::DeleteTableColumn, "삭제할 일반 본문 표의 셀 하나를 선택하세요."),
            (MenuCommand::EqualTableColumns, "한 쪽 일반 HWPX 표에서 너비가 다른 열 두 개 이상을 전체 행에 걸쳐 선택하세요."),
            (MenuCommand::EqualTableRows, "한 쪽 일반 HWPX 표에서 높이가 다른 행 두 개 이상을 전체 열에 걸쳐 선택하세요."),
            (MenuCommand::JoinTableWithNext, "붙일 수 있는 다음 표가 있는 일반 본문 표의 셀을 선택하세요."),
        ] {
            assert!(!edit_menu_enabled(hwnd, menu), "{menu:?} is offered without a table cell");
            command(hwnd, menu);
            fail_on_modal_hook_failure();
            assert_eq!(state.preview.borrow().notice(), Some(refusal), "{menu:?}");
            assert!(state.preview.borrow().is_current_version(version), "{menu:?} changed the document");
            assert!(!edit_menu_enabled(hwnd, MenuCommand::Undo), "{menu:?} left an Undo step");
        }
    });
}

/// R03 (NR-02): closing the window retires its model request before the owner drops.
#[test]
fn r03_window_close_retires_the_model_request_before_the_owner() {
    use windows::Win32::UI::WindowsAndMessaging::WM_QUIT;

    on_worker_desktop("r03_window_close_retires_the_model_request_before_the_owner", || {
        let window = Window::create().unwrap();
        let mut request_id = None;
        let mut cancellation = None;
        window.state.model_session.start(None, None, |id| {
            let worker = ModelJob::shutdown_probe().unwrap();
            request_id = Some(id);
            cancellation = Some(worker.cancellation());
            assert_ne!(unsafe { SetTimer(Some(window.hwnd), id, 1000, None) }, 0);
            Ok(worker)
        }).unwrap();
        let request_id = request_id.unwrap();
        let cancellation = cancellation.unwrap();
        assert!(!cancellation.is_cancelled());
        assert!(window.state.model_session.has_request());

        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None) };
        assert!(!unsafe { IsWindow(Some(window.hwnd)) }.as_bool());
        assert!(cancellation.is_cancelled());
        assert!(!window.state.model_session.has_request());
        assert!(window.state.model_session.finish_current(request_id).is_none());
        assert!(window.state.model_session.retire_request().is_none());
        drop(window);
        assert!(unsafe { PeekMessageW(&mut MSG::default(), None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());

        let fresh = Window::create().unwrap();
        assert!(!fresh.state.model_session.has_request());
        assert!(fresh.state.model_session.finish_current(request_id).is_none());
    });
}

/// R03 (NR-02): a failed first frame destroys the prepared window and a retry with the same profile starts once.
#[test]
fn r03_failed_first_frame_cleans_up_and_the_retry_starts_once() {
    use windows::Win32::UI::WindowsAndMessaging::WM_QUIT;

    on_worker_desktop("r03_failed_first_frame_cleans_up_and_the_retry_starts_once", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let store = ViewPreferencesStore::open(&profile.ensure().unwrap()).unwrap();
        store.save(&store.load().unwrap(), ViewPreferences::FitWidth).unwrap();
        let source = scratch.path().join("startup.hwpx");
        let bytes = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&source, bytes).unwrap();

        let mut failed_hwnd = HWND::default();
        let failed = Window::start(LaunchArguments::Open(source.clone()), |window| {
            failed_hwnd = window.hwnd;
            assert_eq!(window.state.startup_view.get().preference(), ViewPreferences::FitWidth);
            assert!(window.state.active_document_tab().is_some());
            assert!(window.state.preview.borrow().file_path().is_none());
            assert!(window.state.recovery.borrow().is_none());
            Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))
        });
        assert!(failed.is_err());
        assert_ne!(failed_hwnd, HWND::default());
        assert!(!unsafe { IsWindow(Some(failed_hwnd)) }.as_bool());
        assert!(!unsafe { PeekMessageW(&mut MSG::default(), None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());

        let window = Window::start(LaunchArguments::Open(source.clone()), Window::draw_initial_frame).unwrap();
        assert_eq!(window.state.startup_view.get().preference(), ViewPreferences::FitWidth);
        assert!(window.state.first_frame.get());
        assert!(window.state.recovery.borrow().is_some());
        let preview = window.state.preview.borrow();
        assert_eq!(preview.file_path().unwrap().canonicalize().unwrap(), source.canonicalize().unwrap());
        drop(preview);
        drop(window);
        assert_eq!(store.load().unwrap().value(), Some(ViewPreferences::FitWidth));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn open_picker_result_is_rejected_after_the_target_changes() {
    on_worker_desktop("open_picker_result_is_rejected_after_the_target_changes", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let selected = scratch.path().join("selected.hwpx");
        let bytes = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&selected, bytes).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let first = state.active_document_tab();
        let original = state.preview.borrow().document_version();

        state.open_file_with_picker(hwnd, |_| {
            state.preview.borrow_mut().new_document_with_defaults(Default::default()).unwrap();
            Ok(Some(selected.clone()))
        });
        assert_eq!(state.active_document_tab(), first);
        assert_ne!(state.preview.borrow().document_version().document, original.document);
        assert!(state.preview.borrow().file_path().is_none());

        let before_edit = state.preview.borrow().document_version();
        state.open_file_with_picker(hwnd, |_| {
            assert!(state.preview.borrow_mut().insert_character('X'));
            Ok(Some(selected.clone()))
        });
        let after_edit = state.preview.borrow().document_version();
        assert_eq!(state.active_document_tab(), first);
        assert_eq!(after_edit.document, before_edit.document);
        assert_eq!(after_edit.revision, before_edit.revision + 1);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "X");
        assert!(state.preview.borrow().file_path().is_none());

        state.open_file_with_picker(hwnd, |_| {
            assert!(state.create_document_tab(hwnd, None));
            Ok(Some(selected.clone()))
        });
        assert_ne!(state.active_document_tab(), first);
        assert!(state.preview.borrow().file_path().is_none());

        state.open_file_with_picker(hwnd, |_| Ok(Some(selected.clone())));
        assert_eq!(state.preview.borrow().file_path(), Some(selected.as_path()));
        assert_eq!(std::fs::read(selected).unwrap(), bytes);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn partial_window_startup_releases_owned_menu_without_posting_quit() {
    use windows::Win32::UI::WindowsAndMessaging::{IsMenu, WM_QUIT};

    on_worker_desktop("partial_window_startup_releases_owned_menu_without_posting_quit", || {
        let mut hwnd = HWND::default();
        let mut recent = windows::Win32::UI::WindowsAndMessaging::HMENU::default();
        let result = Window::create_with_menu(|owner| {
            hwnd = owner;
            recent = install_document_menu(owner).unwrap();
            Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))
        });
        assert!(result.is_err());
        assert_ne!(hwnd, HWND::default());
        assert_ne!(recent, windows::Win32::UI::WindowsAndMessaging::HMENU::default());
        assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
        assert!(!unsafe { IsMenu(recent) }.as_bool());
        assert!(!unsafe { PeekMessageW(&mut MSG::default(), None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());

        // A successful retry registers the same class and owns its controls until teardown.
        let window = Window::create().unwrap();
        assert!(window.state.recent_menu.get().is_some());
        drop(window);
        assert!(!unsafe { PeekMessageW(&mut MSG::default(), None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());
    });
}

#[test]
fn tab_close_confirmation_rejects_a_different_document_or_revision() {
    use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDYES};

    on_worker_desktop("tab_close_confirmation_rejects_a_different_document_or_revision", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let tab = state.active_document_tab();
        assert!(state.preview.borrow_mut().insert_character('X'));
        assert!(!state.confirm_document_change_with(hwnd, |_| {
            state.preview.borrow_mut().new_document_with_defaults(Default::default()).unwrap();
            IDNO
        }));
        assert_eq!(state.active_document_tab(), tab);
        assert!(!state.preview.borrow().has_unsaved_changes());

        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("close.hwpx");
        let original = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&path, original).unwrap();
        state.preview.borrow_mut().open_file(path.clone()).unwrap();
        assert!(state.preview.borrow_mut().insert_character('X'));
        assert!(!state.confirm_document_change_with(hwnd, |_| {
            assert!(state.preview.borrow_mut().insert_character('Y'));
            IDYES
        }));
        assert_eq!(std::fs::read(path).unwrap(), original);
        assert_eq!(state.active_document_tab(), tab);
        assert!(state.preview.borrow().has_unsaved_changes());

        assert!(!state.confirm_document_change_with(hwnd, |_| {
            assert!(state.create_document_tab(hwnd, None));
            IDNO
        }));
        assert_ne!(state.active_document_tab(), tab);
    });
}

#[test]
fn native_first_general_save_uses_active_workspace_root_and_cancel_preserves_tab() {
    use crate::file_dialog::modal_test::WORKSPACE_FIRST_SAVE_RESULT;
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use jueony_editor_native::Paragraph;
    use jueony_editor_native::workspaces::WorkspaceCommand;

    on_worker_desktop("native_first_general_save_uses_active_workspace_root_and_cancel_preserves_tab", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
        let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        for extension in ["hwp", "hwpx"] {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let root = scratch.path().join(extension);
            std::fs::create_dir(&root).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: extension }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            store.set_work_root(workspace, Some(&root)).unwrap();
            assert!(state.preview.borrow_mut().insert_character('한'));
            let version = state.preview.borrow().document_version();
            let tab = state.active_document_tab();
            let target = root.join(format!("첫 저장.{extension}"));
            let save = |cancel: bool| {
                WORKSPACE_FIRST_SAVE_RESULT.set(Some((!cancel).then(|| target.clone())));
                state.run_file_command(hwnd, FileCommand::Save);
                assert!(WORKSPACE_FIRST_SAVE_RESULT.take().is_none());
            };
            save(true);
            assert!(!target.exists());
            assert!(state.preview.borrow().file_path().is_none());
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(state.active_document_tab(), tab);
            save(false);
            assert_eq!(state.active_document_tab(), tab);
            assert!(state.preview.borrow().file_path().is_some());
            let mut editor = jueony_editor_native::open();
            let document = editor.open_file(target).unwrap();
            assert_eq!(editor.paragraph(document, Paragraph { section: 0, index: 0 }).unwrap(), "한");
            eprintln!("{extension}: workspace first save, reopen and cancel passed");
        }
        MACRO_TEST_PROFILE.replace(None);
    });
}


#[test]
fn native_password_copy_menu_hwp() {
    on_worker_desktop("native_password_copy_menu_hwp", || exercise_password_copy_menu(jueony_editor_native::DocumentFormat::Hwp));
}

#[test]
fn native_password_copy_menu_hwpx() {
    on_worker_desktop("native_password_copy_menu_hwpx", || exercise_password_copy_menu(jueony_editor_native::DocumentFormat::Hwpx));
}

fn exercise_password_copy_menu(format: jueony_editor_native::DocumentFormat) {
    use jueony_editor_native::DocumentFormat;
    use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, PASSWORD_FILTER_EXPECTED};
    use crate::model_dialog::chat_model_win32_test::with_copy_password_driver;

    let (extension, wrong_extension, wire_format) = match format {
        DocumentFormat::Hwp => ("hwp", "hwpx", rhwp_wrap::DocumentFormat::Hwp),
        DocumentFormat::Hwpx => ("hwpx", "hwp", rhwp_wrap::DocumentFormat::Hwpx),
    };
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join(format!("source.{extension}"));
    let cancelled = scratch.path().join(format!("cancelled.{extension}"));
    let copy = scratch.path().join(format!("copy.{extension}"));
    let occupied = scratch.path().join(format!("occupied.{extension}"));
    let contended = scratch.path().join(format!("contended.{extension}"));
    let wrong = scratch.path().join(format!("wrong.{wrong_extension}"));
    let mut editor = jueony_editor_native::open();
    let version = editor.create_document().unwrap();
    editor.save_new_file(version, source.clone()).unwrap();
    let original = std::fs::read(&source).unwrap();
    let window = Window::create().unwrap();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.enable_document_tabs(hwnd).unwrap();
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
    state.load_view_profile(profile);
    state.open_document_path(hwnd, source.clone());
    write_text(hwnd, "한");
    let dirty = state.preview.borrow().dirty_version().unwrap();
    let tab = state.active_document_tab();

    with_copy_password_driver(hwnd, true, || command(hwnd, MenuCommand::SavePasswordCopy));
    assert!(!copy.exists());
    PASSWORD_FILTER_EXPECTED.set(Some(format));
    FORM_SAVE_REQUEST.set(Some((cancelled.clone(), true)));
    with_copy_password_driver(hwnd, false, || command(hwnd, MenuCommand::SavePasswordCopy));
    assert!(FORM_SAVE_REQUEST.take().is_none());
    assert!(PASSWORD_FILTER_EXPECTED.take().is_none());
    assert!(!cancelled.exists());

    std::fs::write(&occupied, b"competing file").unwrap();
    let password = zeroize::Zeroizing::new([b'a'; 16]);
    for target in [&source, &occupied] {
        assert_eq!(state.document_file_session().publish_password_copy(target, &*password, &*password),
            Err(FileError::TargetExists));
    }
    let session = state.document_file_session();
    assert_eq!(session.publish_password_copy(&wrong, &*password, &*password), Err(FileError::FormatMismatch));
    assert!(!wrong.exists());

    PASSWORD_FILTER_EXPECTED.set(Some(format));
    FORM_SAVE_REQUEST.set(Some((contended.clone(), false)));
    let selected = crate::file_dialog::save_password_copy(hwnd, format).unwrap().unwrap();
    assert_eq!(selected.file_name(), contended.file_name());
    assert!(PASSWORD_FILTER_EXPECTED.take().is_none());
    std::fs::write(&selected, b"late competitor").unwrap();
    assert_eq!(session.publish_password_copy(&selected, &*password, &*password), Err(FileError::TargetExists));
    assert_eq!(std::fs::read(&selected).unwrap(), b"late competitor");

    PASSWORD_FILTER_EXPECTED.set(Some(format));
    FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
    with_copy_password_driver(hwnd, false, || command(hwnd, MenuCommand::SavePasswordCopy));
    assert!(FORM_SAVE_REQUEST.take().is_none());
    assert!(PASSWORD_FILTER_EXPECTED.take().is_none());
    let published = std::fs::read(&copy).unwrap();
    assert!(rhwp_wrap::verify_password_protected_copy(&published, wire_format, &*password).is_ok());
    assert!(matches!(editor.open_file(copy), Err(FileError::Document(jueony_editor_native::DocumentError::ProtectedDocument))));
    assert_eq!(std::fs::read(&source).unwrap(), original);
    assert_eq!(std::fs::read(&occupied).unwrap(), b"competing file");
    assert_eq!(state.active_document_tab(), tab);
    assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
    assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "한");
    let captured = state.capture_password_copy().unwrap();
    command(hwnd, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
    assert_ne!(state.preview.borrow().document_version(), dirty);
    assert!(!state.password_copy_capture_is_current(&captured));

    let captured = state.capture_password_copy().unwrap();
    let moved = scratch.path().join(format!("original-id.{extension}"));
    std::fs::rename(&source, &moved).unwrap();
    std::fs::copy(&moved, &source).unwrap();
    assert!(!state.password_copy_capture_is_current(&captured));
    assert_eq!(std::fs::read(moved).unwrap(), original);
}

#[test]
fn native_current_file_session_preserves_failed_saves_and_rebinds_both_formats() {
    use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
    use jueony_editor_native::{DraftRecovery, FileError, Paragraph};
    use jueony_editor_native::view_preferences::ZoomPercent;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand};
    use sha2::{Digest, Sha256};
    use std::io::{BufRead, BufReader};
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    fn file_id(path: &std::path::Path) -> (u64, [u8; 16]) {
        #[repr(C)]
        #[derive(Default)]
        struct Identity { volume: u64, id: [u8; 16] }
        windows::core::link!("kernel32.dll" "system" fn GetFileInformationByHandleEx(
            file: std::os::windows::io::RawHandle, class: i32, info: *mut Identity, size: u32,
        ) -> windows::core::BOOL);
        let file = std::fs::File::open(path).unwrap();
        let mut id = Identity::default();
        assert!(unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), 18, &mut id, size_of::<Identity>() as u32) }.as_bool());
        (id.volume, id.id)
    }

    on_worker_desktop("native_current_file_session_preserves_failed_saves_and_rebinds_both_formats", || {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "저장 검사" }).unwrap() else { panic!("workspace") };
        state.load_view_profile(profile.clone());
        let recovery = DraftRecovery::open(&profile.with_area(ProfileArea::Recovery).ensure().unwrap()).unwrap();
        let preference = ViewPreferences::Percent(ZoomPercent::new(175).unwrap());

        for extension in ["hwp", "hwpx"] {
            let source = scratch.path().join(format!("원본.{extension}"));
            let copy = scratch.path().join(format!("사본.{extension}"));
            let occupied = scratch.path().join(format!("기존.{extension}"));
            let cancelled = scratch.path().join(format!("취소.{extension}"));
            let mut editor = jueony_editor_native::open();
            let empty = editor.create_document().unwrap();
            editor.save_new_file(empty, source.clone()).unwrap();
            let source_bytes = std::fs::read(&source).unwrap();
            std::fs::write(&occupied, b"occupied").unwrap();
            state.open_document_path(hwnd, source.clone());
            state.view.set(View::from_preference(preference));
            write_text(hwnd, "한📝");
            let before_last = state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            write_text(hwnd, "글");
            let dirty = state.preview.borrow().dirty_version().unwrap();

            assert!(matches!(state.document_file_session().save(Some(occupied.clone())), Err(FileError::TargetExists)));
            assert!(matches!(state.document_file_session().open(
                scratch.path().join(format!("없는 파일.{extension}")), state.document_viewport(hwnd),
            ), Err(FileError::NotFound)));
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(std::fs::read(&occupied).unwrap(), b"occupied");

            let source_id = file_id(&source);
            let source_hash = Sha256::digest(&source_bytes);
            let contended = scratch.path().join(format!("경합.{extension}"));
            let replacement = contended.with_extension("replacement");
            std::fs::write(&replacement, &source_bytes).unwrap();
            let replacement_id = file_id(&replacement);
            FORM_SAVE_REQUEST.set(Some((contended.clone(), false)));
            let session = state.document_file_session();
            let (format, _) = session.save_dialog_target(true).unwrap();
            let selected = crate::file_dialog::save_new_document(hwnd, format).unwrap();
            assert_eq!(selected.as_deref(), Some(contended.as_path()));
            std::fs::rename(&replacement, &contended).unwrap();
            assert!(matches!(session.save(selected), Err(FileError::TargetExists)));
            assert!(!replacement.exists(), "replacement performed after Shell selection");
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(file_id(&source), source_id);
            assert_eq!(std::fs::read(&occupied).unwrap(), b"occupied");
            assert_eq!(file_id(&contended), replacement_id);
            for path in [&source, &contended] {
                assert_eq!(Sha256::digest(std::fs::read(path).unwrap()), source_hash);
                let reopened = editor.open_file(path.clone()).unwrap();
                assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }), Ok(""));
            }
            println!("{extension}: same-name replacement after Shell approval preserved source and external target");

            let tab = state.active_document_tab().unwrap();
            let draft = state.preview.borrow().recovery_snapshot(dirty).unwrap();
            let checkpoint = recovery.publish(None, &draft).unwrap();
            let (_, proof) = recovery.inspect_for_discard(&checkpoint).unwrap().unwrap();
            let selection = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                (snapshot.caret, snapshot.anchor)
            };
            let before_cancel = selection();
            FORM_SAVE_REQUEST.set(Some((cancelled.clone(), true)));
            command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert!(!cancelled.exists());
            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(selection(), before_cancel);
            assert_eq!(file_id(&source), source_id);
            assert_eq!(std::fs::read(&source).unwrap(), source_bytes);
            assert_eq!(std::fs::read(&occupied).unwrap(), b"occupied");
            assert!(recovery.check_discard(&proof).unwrap());
            let restored = recovery.read(&checkpoint).unwrap().unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.paragraph(restored, Paragraph { section: 0, index: 0 }), Ok("한📝글"));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, before_last);
            command(hwnd, MenuCommand::Redo);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "한📝글");
            assert_eq!(state.active_document_tab(), Some(tab));
            assert!(recovery.check_discard(&proof).unwrap());
            FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
            command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert_eq!(state.preview.borrow().file_path(), Some(copy.as_path()));
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(state.view.get().preference(), preference);
            assert_eq!(std::fs::read(&source).unwrap(), source_bytes);
            let store = ViewPreferencesStore::open_document(
                &profile.ensure().unwrap(), workspace, &copy.canonicalize().unwrap(),
            ).unwrap();
            assert_eq!(store.load().unwrap().value(), Some(preference));

            // Undo clamps the caret to the shorter text. Redo preserves that byte.
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert_eq!(selection().0, "한📝글".len());
            write_text(hwnd, "끝");
            let save_version = state.preview.borrow().dirty_version().unwrap();
            let copy_hash = Sha256::digest(std::fs::read(&copy).unwrap());
            let copy_id = file_id(&copy);
            let mut locker = Command::new("powershell.exe")
                .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
                    "$ErrorActionPreference='Stop'; $file=[IO.File]::Open($env:JUEONY_TEST_LOCK_PATH,'Open','Read','None'); try { [Console]::WriteLine('locked'); [void][Console]::ReadLine() } finally { $file.Dispose() }"])
                .env("JUEONY_TEST_LOCK_PATH", &copy)
                .creation_flags(0x08000000) // CREATE_NO_WINDOW
                .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
            let release = locker.stdin.take().unwrap();
            let mut ready = String::new();
            BufReader::new(locker.stdout.take().unwrap()).read_line(&mut ready).unwrap();
            let failed = state.document_file_session().save(None);
            drop(release);
            assert!(locker.wait().unwrap().success());
            assert_eq!(ready.trim(), "locked");
            let failure = failed.err().expect("Windows sharing denial must prevent bound save");
            assert!(matches!(failure, FileError::WriteFailed | FileError::PermissionDenied), "{failure:?}");
            assert_eq!(state.preview.borrow().file_path(), Some(copy.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(save_version));
            assert_eq!(file_id(&copy), copy_id);
            assert_eq!(Sha256::digest(std::fs::read(&copy).unwrap()), copy_hash);
            assert_eq!(file_id(&source), source_id);
            assert_eq!(Sha256::digest(std::fs::read(&source).unwrap()), source_hash);
            assert_eq!(std::fs::read(&occupied).unwrap(), b"occupied");
            println!("{extension}: cross-process exclusive share denied bound save: {failure:?}");
            command(hwnd, MenuCommand::Save);
            let reopened = editor.open_file(copy).unwrap();
            assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }).unwrap(), "한📝글끝");
            assert!(!state.preview.borrow().has_unsaved_changes());
        }
    });
}

#[test]
fn new_document_defaults_leave_open_dirty_and_recovered_documents_unchanged() {
    on_test_desktop("NewDocDefaults", |_| {
        use crate::file_dialog::{AFTER_VIEW_BACKUP_APPROVAL, VIEW_BACKUP_REQUEST};
        use crate::new_document_fonts_dialog::{FIRST_FONT_COMBO, RESET};
        use jueony_editor_native::{DocumentFormat, PageLength, PageOrientation, Paragraph, ReplaceText, TextPosition, TextRange};
        use jueony_editor_native::view_preferences::NewDocumentDefaults;
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use windows::Win32::UI::WindowsAndMessaging::{CB_FINDSTRINGEXACT, CB_SETCURSEL, GW_ENABLEDPOPUP, GW_OWNER,
            GetDlgItem, GetWindow, IDCANCEL, IDOK, SetDlgItemTextW};

        enum PaperAction {
            Apply,
            Cancel,
            Peer(PathBuf, NewDocumentDefaults),
        }

        enum FontAction {
            Apply(Vec<String>),
            Cancel(Vec<String>),
            Reset,
        }

        thread_local! {
            static PAPER_ACTION: RefCell<Option<PaperAction>> = const { RefCell::new(None) };
            static FONT_ACTION: RefCell<Option<FontAction>> = const { RefCell::new(None) };
        }

        unsafe extern "system" fn drive_paper_defaults(owner: HWND, message: u32, timer: usize, tick: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner)
                || unsafe { GetDlgItem(Some(dialog), 562) }.is_err()
            { return; }
            let Some(action) = PAPER_ACTION.take() else { return };
            let _ = unsafe { KillTimer(Some(owner), timer) };
            let _ = unsafe { SetDlgItemTextW(dialog, 562, w!("223.52")) };
            if matches!(action, PaperAction::Cancel) {
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
                return;
            }
            if let PaperAction::Peer(directory, defaults) = action {
                let saved = ViewPreferencesStore::open(&directory).and_then(|store| store.save_new_document_defaults(defaults));
                if saved.is_err() {
                    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
                    return;
                }
            }
            unsafe { crate::page_setup_dialog::apply_landscape_in_test(owner, message, timer, tick) };
        }

        unsafe extern "system" fn drive_font_defaults(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner)
                || unsafe { GetDlgItem(Some(dialog), i32::from(FIRST_FONT_COMBO)) }.is_err()
            { return; }
            let Some(action) = FONT_ACTION.take() else { return };
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let FontAction::Apply(names) | FontAction::Cancel(names) = &action {
                assert_eq!(names.len(), 7);
                for (language, name) in names.iter().enumerate() {
                    let combo = unsafe { GetDlgItem(Some(dialog), i32::from(FIRST_FONT_COMBO) + language as i32) }.unwrap();
                    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
                    let row = unsafe { SendMessageW(combo, CB_FINDSTRINGEXACT, Some(WPARAM(usize::MAX)), Some(LPARAM(name.as_ptr() as isize))) }.0;
                    assert!(row >= 0, "missing blank-template face in language slot {language}");
                    let selected = unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(row as usize)), None) }.0;
                    assert_eq!(selected, row);
                }
            }
            let button = match action {
                FontAction::Apply(_) => IDOK.0 as usize,
                FontAction::Cancel(_) => IDCANCEL.0 as usize,
                FontAction::Reset => usize::from(RESET),
            };
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button)), None); }
        }

        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let settings_directory = profile.ensure().unwrap();
        let store = ViewPreferencesStore::open(&settings_directory).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "첫 업무" }).unwrap();
        let first = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "둘째 업무" }).unwrap();
        let second = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let p = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: p, byte: 0 };
        let blank = editor.create_document().unwrap();
        let original_paper = editor.section_page_setup(blank, 0).unwrap();
        let original_fonts = editor.body_font_ids_at(blank, at).unwrap();
        let font_names_at = |editor: &jueony_editor_native::Jueony, version| {
            editor.body_font_ids_at(version, at).unwrap().into_iter().enumerate().map(|(language, id)| {
                editor.font_declarations(version, language).unwrap().into_iter()
                    .find(|(candidate, _)| *candidate == id).unwrap().1
            }).collect::<Vec<_>>()
        };
        let original_font_names = font_names_at(&editor, blank);
        let mut fonts = original_fonts;
        let mut font_names = Vec::new();
        for (language, id) in fonts.iter_mut().enumerate() {
            let declarations = editor.font_declarations(blank, language).unwrap();
            if let Some((alternative, _)) = declarations.iter().find(|(candidate, name)| {
                *candidate != *id && declarations.iter().filter(|(_, other)| other == name).count() == 1
            }) {
                *id = *alternative;
            }
            font_names.push(declarations.into_iter().find(|(candidate, _)| *candidate == *id).unwrap().1);
        }
        assert_ne!(fonts, original_fonts, "blank fixture must declare a different font");
        let paper = jueony_editor_native::SectionPageSetup {
            paper_width: PageLength(63360), orientation: PageOrientation::Landscape,
            margins: jueony_editor_native::PageMargins { left: PageLength(7200), ..original_paper.margins },
            ..original_paper
        };
        let font_only = NewDocumentDefaults { paper: None, font_ids: Some(fonts) };
        let defaults = NewDocumentDefaults { paper: Some(paper), font_ids: Some(fonts) };
        let edited = editor.replace_text(ReplaceText { version: blank, range: TextRange { paragraph: p, bytes: 0..0 }, replacement: "원문" }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(edited, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let open = || {
                use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_QUIT};
                let mut quit = MSG::default();
                while unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool() {}
                let window = Window::create().unwrap();
                window.state.load_view_profile(profile.clone());
                window.state.enable_document_tabs(window.hwnd).unwrap();
                window
            };
            let window = open();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            assert!(window.state.create_document_tab(window.hwnd, Some(source.clone())));
            unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM('가' as usize)), Some(LPARAM(1))) };
            let dirty = window.state.preview.borrow().dirty_version().unwrap();
            let recovery = window.state.preview.borrow().recovery_snapshot(dirty).unwrap();
            let change_fonts = |action| {
                let tab = window.state.active_document_tab();
                FONT_ACTION.replace(Some(action));
                let timer = unsafe { SetTimer(Some(window.hwnd), 0x618, 25, Some(drive_font_defaults)) };
                assert_ne!(timer, 0);
                command(window.hwnd, MenuCommand::NewDocumentFontDefaults);
                let _ = unsafe { KillTimer(Some(window.hwnd), timer) };
                assert!(FONT_ACTION.take().is_none(), "{ext}: font defaults modal must open on its owner");
                assert_eq!(window.state.active_document_tab(), tab);
                assert_eq!(window.state.preview.borrow().dirty_version(), Some(dirty));
            };
            let prior_defaults = store.load_new_document_defaults().unwrap();
            if ext == "hwp" {
                change_fonts(FontAction::Cancel(font_names.clone()));
                assert_eq!(store.load_new_document_defaults().unwrap(), prior_defaults);
                assert!(!settings_directory.join("new-document-defaults.json").exists());
            }
            change_fonts(FontAction::Apply(font_names.clone()));
            assert_eq!(store.load_new_document_defaults().unwrap(), NewDocumentDefaults { paper: prior_defaults.paper, ..font_only });
            let change_paper = |action| {
                let tab = window.state.active_document_tab();
                PAPER_ACTION.replace(Some(action));
                let timer = unsafe { SetTimer(Some(window.hwnd), 0x617, 25, Some(drive_paper_defaults)) };
                assert_ne!(timer, 0);
                command(window.hwnd, MenuCommand::NewDocumentPaperDefaults);
                let _ = unsafe { KillTimer(Some(window.hwnd), timer) };
                assert!(PAPER_ACTION.take().is_none(), "{ext}: settings modal must open on its owner");
                assert_eq!(window.state.active_document_tab(), tab);
                assert_eq!(window.state.preview.borrow().dirty_version(), Some(dirty));
                assert_eq!(window.state.preview.borrow().current_page_setup().unwrap().2, original_paper);
            };
            if ext == "hwp" {
                let settings = settings_directory.join("new-document-defaults.json");
                let before = std::fs::read(&settings).unwrap();
                change_paper(PaperAction::Cancel);
                assert_eq!(std::fs::read(settings).unwrap(), before);
                let peer = NewDocumentDefaults { paper: Some(original_paper), ..font_only };
                change_paper(PaperAction::Peer(settings_directory.clone(), peer));
                assert_eq!(store.load_new_document_defaults().unwrap(), peer);
                assert!(window.state.preview.borrow().notice().unwrap_or_default().contains("다시 확인"));
            }
            change_paper(PaperAction::Apply);
            assert_eq!(store.load_new_document_defaults().unwrap(), defaults);
            if ext == "hwp" {
                change_fonts(FontAction::Reset);
                assert_eq!(store.load_new_document_defaults().unwrap(), NewDocumentDefaults { font_ids: None, ..defaults });
                change_fonts(FontAction::Apply(font_names.clone()));
                assert_eq!(store.load_new_document_defaults().unwrap(), defaults);
            }
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
            assert!(window.state.create_document_tab(window.hwnd, None));
            assert!(window.state.preview.borrow().dirty_version().is_none());
            assert_eq!(window.state.preview.borrow().current_page_setup().unwrap().2, paper);
            window.state.cycle_document_tab(window.hwnd, true);
            assert_eq!(window.state.preview.borrow().dirty_version(), Some(dirty));
            let restored = recovery.restore(&mut editor).unwrap();
            assert_eq!(editor.section_page_setup(restored, 0).unwrap(), original_paper);
            assert_eq!(font_names_at(&editor, restored), original_font_names);
            assert!(editor.paragraph(restored, p).unwrap().contains('가'));
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            drop(window);
            let fresh = open();
            assert_eq!(fresh.state.new_document_defaults().unwrap(), defaults);
            assert!(fresh.state.create_document_tab(fresh.hwnd, Some(source.clone())));
            assert_eq!(fresh.state.preview.borrow().current_page_setup().unwrap().2, original_paper);
            assert!(fresh.state.create_document_tab(fresh.hwnd, None));
            assert_eq!(fresh.state.preview.borrow().current_page_setup().unwrap().2, paper);

            let settings = profile.existing().unwrap().unwrap().join("new-document-defaults.json");
            let good_settings = std::fs::read(&settings).unwrap();
            let future = br#"{"schema":19,"defaults":{"paper":null,"font_ids":null}}"#;
            std::fs::write(&settings, future).unwrap();
            let before = fresh.state.preview.borrow().page_with_version().unwrap().0;
            assert!(!fresh.state.create_document_tab(fresh.hwnd, None));
            assert_eq!(fresh.state.preview.borrow().page_with_version().unwrap().0, before);
            assert_eq!(std::fs::read(&settings).unwrap(), future);
            std::fs::write(&settings, &good_settings).unwrap();

            let transfer = |menu, path: &std::path::Path, cancel| {
                VIEW_BACKUP_REQUEST.set(Some((path.to_path_buf(), cancel)));
                command(fresh.hwnd, menu);
                assert!(VIEW_BACKUP_REQUEST.take().is_none(), "{ext}: native defaults backup picker must open");
            };
            let backup = scratch.path().join(format!("defaults-{ext}.json"));
            if ext == "hwp" {
                transfer(MenuCommand::ExportNewDocumentDefaults, &backup, true);
                assert!(!backup.exists());
                let existing = scratch.path().join("existing.json");
                std::fs::write(&existing, b"existing file").unwrap();
                transfer(MenuCommand::ExportNewDocumentDefaults, &existing, false);
                assert_eq!(std::fs::read(existing).unwrap(), b"existing file");
            }
            transfer(MenuCommand::ExportNewDocumentDefaults, &backup, false);
            let backup_bytes = std::fs::read(&backup).unwrap();
            let raw: serde_json::Value = serde_json::from_slice(&backup_bytes).unwrap();
            assert_eq!(raw, serde_json::json!({
                "format": "jueony-new-document-defaults", "version": 1, "paper": paper, "font_names": font_names,
            }));

            let separate_root = scratch.path().join(format!("other-profile-{ext}"));
            std::fs::create_dir(&separate_root).unwrap();
            let separate = ProfileDirectory::from_local_app_data(&separate_root, ProfileArea::ViewPreferences).unwrap();
            let separate_directory = separate.ensure().unwrap();
            let separate_store = ViewPreferencesStore::open(&separate_directory).unwrap();
            let startup = ViewPreferences::ActualSize;
            separate_store.save(&separate_store.load().unwrap(), startup).unwrap();
            fresh.state.load_view_profile(separate);
            assert_eq!(fresh.state.new_document_defaults().unwrap(), NewDocumentDefaults::default());
            assert!(fresh.state.create_document_tab(fresh.hwnd, None));
            assert_eq!(fresh.state.preview.borrow().current_page_setup().unwrap().2, original_paper);
            let before_tab = fresh.state.active_document_tab();
            let before_revision = fresh.state.preview.borrow().page_with_version().unwrap().0;
            let separate_defaults = separate_directory.join("new-document-defaults.json");
            if ext == "hwp" {
                transfer(MenuCommand::ImportNewDocumentDefaults, &backup, true);
                assert!(!separate_defaults.exists());
                let mut invalid = raw.clone();
                invalid["version"] = serde_json::json!(9);
                let invalid_path = scratch.path().join("invalid-defaults.json");
                std::fs::write(&invalid_path, serde_json::to_vec(&invalid).unwrap()).unwrap();
                transfer(MenuCommand::ImportNewDocumentDefaults, &invalid_path, false);
                assert_eq!(fresh.state.preview.borrow().notice(), Some("이 버전의 새 문서 기본값 백업을 열 수 없습니다."));
                assert!(!separate_defaults.exists());
                let mut invalid = raw;
                invalid["font_names"][0] = serde_json::json!("선언되지 않은 테스트 글꼴");
                std::fs::write(&invalid_path, serde_json::to_vec(&invalid).unwrap()).unwrap();
                transfer(MenuCommand::ImportNewDocumentDefaults, &invalid_path, false);
                assert!(!separate_defaults.exists());
                let locked_source = backup.clone();
                let peer_directory = separate_directory.clone();
                AFTER_VIEW_BACKUP_APPROVAL.replace(Some(Box::new(move || {
                    assert_eq!(std::fs::write(locked_source, b"overwrite").unwrap_err().raw_os_error(), Some(32));
                    ViewPreferencesStore::open(&peer_directory).unwrap().save_new_document_defaults(font_only).unwrap();
                })));
                transfer(MenuCommand::ImportNewDocumentDefaults, &backup, false);
                assert!(AFTER_VIEW_BACKUP_APPROVAL.with_borrow(Option::is_none));
                assert_eq!(separate_store.load_new_document_defaults().unwrap(), font_only);
                assert!(fresh.state.preview.borrow().notice().unwrap_or_default().contains("다시 확인"));
            }
            transfer(MenuCommand::ImportNewDocumentDefaults, &backup, false);
            assert!(AFTER_VIEW_BACKUP_APPROVAL.with_borrow(Option::is_none));
            assert_eq!(separate_store.load_new_document_defaults().unwrap(), defaults);
            assert_eq!(separate_store.load().unwrap().value(), Some(startup));
            assert_eq!(fresh.state.startup_view.get().preference(), startup);
            assert_eq!(fresh.state.active_document_tab(), before_tab);
            assert_eq!(fresh.state.preview.borrow().page_with_version().unwrap().0, before_revision);
            assert_eq!(fresh.state.preview.borrow().current_page_setup().unwrap().2, original_paper);
            assert_eq!(std::fs::read(&settings).unwrap(), good_settings);
            assert_eq!(std::fs::read(&backup).unwrap(), backup_bytes);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            assert!(fresh.state.create_document_tab(fresh.hwnd, None));
            unsafe { SendMessageW(fresh.hwnd, WM_CHAR, Some(WPARAM('새' as usize)), Some(LPARAM(1))) };
            let target = scratch.path().join(format!("new.{ext}"));
            fresh.state.preview.borrow_mut().save_new_file(target.clone()).unwrap();
            let created = editor.open_file(target).unwrap();
            assert_eq!(editor.section_page_setup(created, 0).unwrap(), paper);
            // HWPX can remap resource IDs, so compare the resolved font names.
            assert_eq!(font_names_at(&editor, created), font_names);
        }
    });
}

#[test]
fn native_macro_v1_preview_cancel_approve_and_reopen_both_formats() {
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, IDOK, KillTimer, SetTimer};
    thread_local! {
        static APPROVE: Cell<bool> = const { Cell::new(false) };
        static REVIEWED: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }).ok().filter(|popup| *popup != owner)
            else { return };
        let mut title = [0u16; 96];
        let length = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
        let title = String::from_utf16_lossy(&title[..length]);
        if title == "저장된 반복 치환" {
            let id = crate::macro_library_dialog::IMPORT_DEFINITION;
            assert!(unsafe { GetDlgItem(Some(popup), i32::from(id)) }.is_ok());
            unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(id as usize)), None) };
        } else if title == "이전 반복 치환 정의 미리 보기" {
            REVIEWED.set(true);
            let _ = unsafe { KillTimer(Some(owner), timer) };
            let cmd = if APPROVE.get() { IDOK } else { IDCANCEL };
            unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(cmd.0 as usize)), None) };
        }
    }
    on_test_desktop("MacroImport", |_| {
        use crate::file_dialog::VIEW_BACKUP_REQUEST;
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let scratch = tempfile::tempdir().unwrap();
        for (ext, original) in [
            ("hwp", include_bytes!("../tests/fixtures/story.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/story.hwpx").as_slice()),
        ] {
            let trial = tempfile::tempdir_in(scratch.path()).unwrap();
            let profile = ProfileDirectory::from_local_app_data(trial.path(), ProfileArea::Workspaces).unwrap();
            let mut workspaces = WorkspaceStore::open(&profile.ensure().unwrap()).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
            let other = workspaces.state().active_workspace().unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            let macro_path = profile.with_area(ProfileArea::MacroDefinitions).ensure().unwrap();
            let store = MacroStore::open(&macro_path).unwrap();
            store.save(other, "유지", "원문", "대체").unwrap();
            let input = trial.path().join("legacy.json");
            let bytes = serde_json::to_vec(&serde_json::json!({"schema":1,"workspace":workspace,"definitions":[
                {"name":"합성 정의","needle_template":"본문","replacement_template":"정리"}
            ]})).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let document = trial.path().join(format!("story.{ext}"));
            std::fs::write(&document, original).unwrap();
            let open = || {
                use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_QUIT};
                let mut quit = MSG::default();
                while unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool() {}
                let window = Window::create().unwrap();
                window.state.open_document_path(window.hwnd, document.clone());
                window
            };
            let window = open();
            let run = |window: &Window, approve| {
                APPROVE.set(approve);
                REVIEWED.set(false);
                VIEW_BACKUP_REQUEST.set(Some((input.clone(), false)));
                assert_ne!(unsafe { SetTimer(Some(window.hwnd), 223, 20, Some(drive)) }, 0);
                window.state.open_macro_library_in(window.hwnd, Ok(profile.clone()));
                assert!(REVIEWED.get());
            };
            run(&window, false);
            assert!(store.list(workspace).unwrap().is_empty());
            run(&window, true);
            assert_eq!(store.list(workspace).unwrap()[0].name(), "합성 정의");
            let saved = macro_path.join(format!("macro-definitions-{}.json", workspace.get()));
            let committed = std::fs::read(&saved).unwrap();
            drop(window);
            let reopened = open();
            assert_eq!(reopened.state.preview.borrow().paragraph_snapshot().unwrap().text, "본문 유지");
            run(&reopened, true);
            assert!(reopened.state.preview.borrow().notice().unwrap().contains("변경되었습니다"));
            assert_eq!(std::fs::read(saved).unwrap(), committed);
            assert_eq!(store.list(other).unwrap()[0].name(), "유지");
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            assert_eq!(std::fs::read(document).unwrap(), original);
        }
    });
}

#[test]
fn native_paragraph_solid_border_preserves_fill_and_direct2d_pixels() {
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition};

    fn change_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("ParagraphSolidBorder", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let first = Paragraph { section: 0, index: 0 };
        let next = Paragraph { index: 1, ..first };
        let at = TextPosition { paragraph: first, byte: 0 };
        let blank = editor.create_document().unwrap();
        let source = editor.paste_body(blank, at, at, "한🙂A\n이웃 문단").unwrap().version;
        let fill = [248, 226, 139];
        let stroke = [28, 66, 136];
        let source = editor.set_paragraph_solid_background(source, first, fill).unwrap();
        let marker = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 0]);
        let submit = |value, callback| drive_single_line_dialog(
            &window, MenuCommand::ParagraphSolidBorder, "문단 실선 테두리", value, callback,
        );
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("border-source.{ext}"));
            let original = editor.encode_document(source, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            let baseline = editor.open_document(&original).unwrap();
            let fonts = editor.body_font_ids_at(baseline, at).unwrap();
            let styles = [editor.paragraph_style(baseline, first).unwrap(), editor.paragraph_style(baseline, next).unwrap()];
            state.open_document_path(hwnd, input.clone());
            for _ in 0..2 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            submit(None, None);
            assert_eq!(revision(), before);
            submit(Some("#1C4288"), Some(change_selection));
            assert_eq!(revision(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            submit(Some("#1C4288"), None);
            assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);

            let (bounds, rendered_color, _) = state.preview.borrow().page().unwrap().paragraph_borders[0];
            assert_eq!(rendered_color, stroke);
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let view = state.view.get().page(width, height, state.preview.borrow().sheet());
            let scale = f64::from(dpi(hwnd)) / 96.0;
            let px = |x: f64| ((f64::from(view.left) + x * f64::from(view.zoom)) * scale).round() as i32
                + state.document_client_left(hwnd);
            let py = |y: f64| ((f64::from(view.top) + y * f64::from(view.zoom)) * scale).round() as i32
                + state.tab_height.get() as i32;
            let y = py(bounds.y + bounds.height * 0.5);
            let x = px(bounds.x + bounds.width * 0.8);
            let left = px(bounds.x);
            let mut points: Vec<_> = (-2..=2).map(|offset| (left + offset, y)).collect();
            points.push((x, y));
            state.renderer.borrow_mut().sample_window_pixels(points);
            let pixels = |has_stroke| {
                window.draw_initial_frame().unwrap();
                let render = state.renderer.borrow();
                let pixels = render.sampled_window_pixels();
                assert_eq!(pixels.len(), 6);
                // Stroke edge pixels can be antialiased at the current window zoom.
                let near_stroke = |pixel: u32| pixel.to_le_bytes()[..3].iter().zip(stroke)
                    .map(|(&actual, expected)| u16::from(actual.abs_diff(expected))).sum::<u16>() < 52;
                assert_eq!(pixels[..5].iter().copied().any(near_stroke), has_stroke, "{ext}: {pixels:?}");
                assert_eq!(pixels[5] & 0xffffff, marker(fill), "{ext}: {pixels:?}");
            };
            pixels(true);
            let verify = |editor: &mut jueony_editor_native::Jueony, label, expected| {
                let path = scratch.path().join(format!("border-{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let saved = editor.open_file(path.clone()).unwrap();
                assert_eq!(editor.paragraph_solid_border(saved, first), Ok(expected));
                assert_eq!(editor.paragraph_solid_background(saved, first), Ok(Some(fill)));
                assert_eq!(editor.paragraph_solid_border(saved, next), Ok(None));
                assert_eq!(editor.body_font_ids_at(saved, at), Ok(fonts));
                assert_eq!(editor.paragraph_style(saved, first), Ok(styles[0]));
                assert_eq!(editor.paragraph_style(saved, next), Ok(styles[1]));
                path
            };
            let applied = verify(&mut editor, "applied", Some(stroke));
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo", None);
            pixels(false);
            state.open_document_path(hwnd, applied);
            pixels(true);
            assert!(std::fs::read(input).unwrap() == original);
        }
    });
}

#[test]
fn native_paragraph_solid_fill_preserves_selection_and_neighbor_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, Paragraph, ParagraphAlignment, TextPosition};

    fn move_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("ParagraphSolidFill", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let first = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..first };
        let at = TextPosition { paragraph: first, byte: 0 };
        let blank = editor.create_document().unwrap();
        let source = editor.paste_body(blank, at, at, "한🙂글\n이웃 문단").unwrap().version;
        let source = editor.set_paragraph_alignment(source, first, ParagraphAlignment::Center).unwrap();
        let submit = |value, callback| drive_single_line_dialog(
            &window, MenuCommand::ParagraphSolidBackground, "문단 단색 배경", value, callback,
        );
        let color = [248, 226, 139];
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("paragraph-fill-source.{ext}"));
            let bytes = editor.encode_document(source, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let initial = editor.open_file(input.clone()).unwrap();
            let styles = [editor.paragraph_style(initial, first).unwrap(), editor.paragraph_style(initial, neighbor).unwrap()];
            state.open_document_path(hwnd, input.clone());
            for _ in 0..2 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            submit(None, None);
            submit(Some("#12X456"), None);
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);
            submit(Some("#F8E28B"), Some(move_selection));
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            submit(Some("#F8E28B"), None);
            assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            let applied = version();
            submit(Some("#F8E28B"), None);
            assert_eq!(version(), applied);
            window.draw_initial_frame().unwrap();
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let [(_, actual)] = page.paragraph_backgrounds.as_slice() else { panic!("{ext}: {:?}", page.paragraph_backgrounds) };
                assert_eq!(*actual, color);
            }
            let verify = |editor: &mut jueony_editor_native::Jueony, label, expected| {
                let output = scratch.path().join(format!("paragraph-fill-{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph_solid_background(reopened, first), Ok(expected));
                assert_eq!(editor.paragraph_solid_background(reopened, neighbor), Ok(None));
                assert_eq!(editor.paragraph_style(reopened, first), Ok(styles[0]));
                assert_eq!(editor.paragraph_style(reopened, neighbor), Ok(styles[1]));
                assert_eq!(editor.paragraph_alignment(reopened, first), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.paragraph(reopened, neighbor), Ok("이웃 문단"));
                let page = &editor.page_layout(reopened, 0..1).unwrap().pages[0];
                assert_eq!(page.paragraph_backgrounds.iter().map(|&(_, color)| color).collect::<Vec<_>>(),
                    expected.into_iter().collect::<Vec<_>>());
            };
            verify(&mut editor, "applied", Some(color));
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo", None);
            assert!(std::fs::read(input).unwrap() == bytes);
        }
    });
}

#[test]
fn native_new_basic_bullet_round_trips_mapping_with_one_undo() {
    use super::window_body_font::tests::{operate_popup, operate_popup_with};
    use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ParagraphNumbering, TextPosition};
    use std::io::Read;

    fn move_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("NewBasicBullet", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..paragraph };
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph, byte: 0 };
        let style = editor.paragraph_style_declarations(blank).unwrap().into_iter().find(|(_, name)| name == "본문").unwrap().0;
        let body = editor.paste_body(blank, at, at, "한🙂글\n기존 번호").unwrap().version;
        let body = editor.set_paragraph_style(body, neighbor, style).unwrap();
        let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
        let body = editor.set_paragraph_numbering(body, neighbor, numbering).unwrap();
        let fixture = bullet_fixture(&mut editor, body);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("bullet-source.{extension}"));
            let original = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            let source = editor.open_file(input.clone()).unwrap();
            let old = editor.paragraph_bullet_declarations(source).unwrap();
            let available = editor.new_basic_bullet_characters(source, paragraph).unwrap();
            let character = available[0];
            assert!(!available.contains(&old[0].1));
            assert_eq!(editor.create_basic_bullet(source, paragraph, old[0].1), Err(DocumentError::InvalidRange));
            assert_eq!(editor.create_basic_bullet(source, neighbor, character), Err(DocumentError::Unsupported));
            let old_count = editor.paragraph_numbering_definition_count(source).unwrap();
            let id = old.last().unwrap().0 + 1;
            let mut new = old.clone();
            new.push((id, character));
            state.open_document_path(hwnd, input.clone());
            for _ in 0..2 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            operate_popup(hwnd, MenuCommand::CreateBasicBullet, None);
            assert_eq!(version(), before);
            operate_popup_with(hwnd, MenuCommand::CreateBasicBullet, Some(b'1'), Some(move_selection));
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            operate_popup(hwnd, MenuCommand::CreateBasicBullet, Some(b'1'));
            assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            let verify = |editor: &mut jueony_editor_native::Jueony, label, expected, definitions: &Vec<(u16, char)>| {
                let output = scratch.path().join(format!("bullet-{label}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output.clone()).unwrap();
                assert_eq!(editor.paragraph_bullet(reopened, paragraph), Ok(expected));
                assert_eq!(editor.paragraph_bullet_declarations(reopened).unwrap(), *definitions);
                assert_eq!(editor.paragraph_numbering_definition_count(reopened), Ok(old_count));
                assert_eq!(editor.paragraph_numbering(reopened, neighbor), Ok(numbering));
                assert_eq!(editor.paragraph_style(reopened, neighbor), Ok(style));
                if format == DocumentFormat::Hwpx {
                    let mut archive = zip::ZipArchive::new(std::fs::File::open(output).unwrap()).unwrap();
                    let mut xml = String::new();
                    archive.by_name("Contents/header.xml").unwrap().read_to_string(&mut xml).unwrap();
                    let tree = roxmltree::Document::parse(&xml).unwrap();
                    let bullets = tree.descendants().find(|node| node.tag_name().name() == "bullets").unwrap();
                    assert_eq!(bullets.attribute("itemCnt").unwrap().parse::<usize>().unwrap(), definitions.len());
                    for (id, character) in definitions {
                        let id = id.to_string();
                        let entry = bullets.children().find(|node| node.attribute("id") == Some(id.as_str())).unwrap();
                        assert_eq!(entry.attribute("char"), Some(character.to_string().as_str()));
                    }
                }
            };
            verify(&mut editor, "created", Some(id), &new);
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo", None, &old);
            command(hwnd, MenuCommand::Redo);
            verify(&mut editor, "redo", Some(id), &new);
            assert!(std::fs::read(input).unwrap() == original);
        }
    });
}

#[test]
fn native_character_bullet_popup_preserves_numbering_styles_and_history() {
    use crate::window::window_body_font::tests::{operate_popup, operate_popup_with};
    use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ParagraphAlignment,
        ParagraphNumbering, ReplaceText, TextPosition, TextRange};

    fn move_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("CharacterBullet", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let first = Paragraph { section: 0, index: 0 };
        let next = Paragraph { section: 0, index: 1 };
        let blank = editor.create_document().unwrap();
        let text = "한🙂글";
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: text,
        }).unwrap();
        let version = editor.split_paragraph(version, TextPosition { paragraph: first, byte: text.len() }).unwrap().version;
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: next, bytes: 0..0 }, replacement: "기존 번호",
        }).unwrap();
        let version = editor.set_paragraph_alignment(version, first, ParagraphAlignment::Center).unwrap();
        let number = Some(ParagraphNumbering { definition_id: 1, level: 0 });
        let version = editor.set_paragraph_numbering(version, next, number).unwrap();
        assert_eq!(editor.set_paragraph_bullet(version, next, None), Err(DocumentError::Unsupported));
        let style = editor.paragraph_style(version, first).unwrap();
        let next_style = editor.paragraph_style(version, next).unwrap();
        let prepared = bullet_fixture(&mut editor, version);
        for (suffix, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let input = scratch.path().join(format!("source.{suffix}"));
            let bytes = editor.encode_document(prepared, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let source = editor.open_document(&bytes).unwrap();
            let declarations = editor.paragraph_bullet_declarations(source).unwrap();
            let bullet = declarations[0].0;
            let number_count = editor.paragraph_numbering_definition_count(source).unwrap();
            assert_eq!(editor.set_paragraph_bullet(source, first, Some(0)), Err(DocumentError::InvalidRange));
            state.open_document_path(hwnd, input.clone());
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
            shortcut(state, hwnd, VK_RIGHT.0, false, true);
            assert!(state.preview.borrow().has_body_span());
            command(hwnd, MenuCommand::ParagraphBullet);
            assert_eq!(revision(), before);
            assert!(state.preview.borrow().has_body_span());
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            for _ in 0..3 { shortcut(state, hwnd, VK_LEFT.0, false, false); }
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            operate_popup(hwnd, MenuCommand::ParagraphBullet, None);
            assert_eq!(revision(), before);
            operate_popup_with(hwnd, MenuCommand::ParagraphBullet, Some(b'2'), Some(move_selection));
            assert_eq!(revision(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            assert_eq!(selection(), selected);
            operate_popup(hwnd, MenuCommand::ParagraphBullet, Some(b'2'));
            let applied = revision();
            assert_eq!(applied.revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            operate_popup(hwnd, MenuCommand::ParagraphBullet, Some(b'2'));
            assert_eq!(revision(), applied);
            let verify = |editor: &mut jueony_editor_native::Jueony, tag: &str, expected| {
                let out = scratch.path().join(format!("{tag}.{suffix}"));
                state.preview.borrow_mut().save_new_file(out.clone()).unwrap();
                let reopened = editor.open_file(out).unwrap();
                assert_eq!(editor.paragraph_bullet(reopened, first), Ok(expected));
                assert_eq!(editor.paragraph_numbering(reopened, next), Ok(number));
                assert_eq!(editor.paragraph_bullet_declarations(reopened), Ok(declarations.clone()));
                assert_eq!(editor.paragraph_numbering_definition_count(reopened), Ok(number_count));
                assert_eq!(editor.paragraph(reopened, next), Ok("기존 번호"));
                assert_eq!(editor.paragraph_style(reopened, first), Ok(style));
                assert_eq!(editor.paragraph_style(reopened, next), Ok(next_style));
                assert_eq!(editor.paragraph_alignment(reopened, first), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.paragraph(reopened, first), Ok(text));
            };
            verify(&mut editor, "applied", Some(bullet));
            operate_popup(hwnd, MenuCommand::ParagraphBullet, Some(b'1'));
            assert_eq!(revision().revision, applied.revision + 1);
            assert_eq!(selection(), selected);
            verify(&mut editor, "cleared", None);
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo-clear", Some(bullet));
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo-apply", None);
            command(hwnd, MenuCommand::Redo);
            verify(&mut editor, "redo-apply", Some(bullet));
            command(hwnd, MenuCommand::Redo);
            verify(&mut editor, "redo-clear", None);
            operate_popup(hwnd, MenuCommand::ParagraphBullet, Some(b'2'));
            verify(&mut editor, "reapplied", Some(bullet));
            assert!(std::fs::read(input).unwrap() == bytes);
        }
    });
}

fn bullet_fixture(
    editor: &mut jueony_editor_native::Jueony, version: jueony_editor_native::DocumentVersion,
) -> jueony_editor_native::DocumentVersion {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    if !editor.paragraph_bullet_declarations(version).unwrap().is_empty() {
        return version;
    }
    let bytes = editor.encode_document(version, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/header.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let range = tree.descendants().find(|node| node.tag_name().name() == "bullets")
                .map(|node| node.range()).unwrap_or_else(|| {
                    let end = xml.find("</hh:refList>").unwrap();
                    end..end
                });
            xml.replace_range(range, r#"<hh:bullets itemCnt="1"><hh:bullet id="1" char="●" useImage="0"><hh:paraHead charPrIDRef="0"/></hh:bullet></hh:bullets>"#);
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    editor.open_document(&output.finish().unwrap().into_inner()).unwrap()
}

#[test]
fn native_basic_numbering_clone_keeps_source_and_has_one_undo_in_both_formats() {
    use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, DocumentError, DocumentFormat, Paragraph, ParagraphNumbering, TextPosition};

    fn move_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("CloneNumbering", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..paragraph };
        let at = TextPosition { paragraph, byte: 0 };
        let blank = editor.create_document().unwrap();
        let text = editor.paste_body(blank, at, at, "한🙂글\n번호 원본").unwrap().version;
        let (fixture, source_id) = editor.create_basic_numbering(text, neighbor,
            BasicNumbering { pattern: BasicNumberingPattern::Parenthesized, level: 0, start: 23 }).unwrap();
        let source_number = Some(ParagraphNumbering { definition_id: source_id, level: 0 });
        let choice = format!("{source_id}:1");
        let submit = |value, callback| drive_single_line_dialog(
            &window, MenuCommand::CloneBasicNumbering, "기본 문단 번호 모양 복제", value, callback,
        );
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("clone-source.{ext}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let source = editor.open_file(input.clone()).unwrap();
            let count = editor.paragraph_numbering_definition_count(source).unwrap();
            let catalog = editor.cloneable_basic_numberings(source).unwrap();
            assert!(catalog.contains(&source_id));
            let styles = [editor.paragraph_style(source, paragraph).unwrap(), editor.paragraph_style(source, neighbor).unwrap()];
            let direct = editor.open_document(&bytes).unwrap();
            let (new, id) = editor.clone_basic_numbering(direct, paragraph, source_id, 0).unwrap();
            assert_eq!(id, count + 1);
            assert_eq!(editor.clone_basic_numbering(direct, paragraph, source_id, 0), Err(DocumentError::StaleVersion));
            assert_eq!(editor.paragraph_numbering(new, neighbor), Ok(source_number));
            state.open_document_path(hwnd, input.clone());
            for _ in 0..2 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            submit(None, None);
            submit(Some("65535:1"), None);
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);
            submit(Some(&choice), Some(move_selection));
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            submit(Some(&choice), None);
            assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            let copied = Some(ParagraphNumbering { definition_id: count + 1, level: 0 });
            let verify = |editor: &mut jueony_editor_native::Jueony, label, expected, definitions| {
                let path = scratch.path().join(format!("clone-{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let saved = editor.open_file(path).unwrap();
                assert_eq!(editor.paragraph_numbering_definition_count(saved), Ok(definitions));
                assert_eq!(editor.paragraph_numbering(saved, paragraph), Ok(expected));
                assert_eq!(editor.paragraph_numbering(saved, neighbor), Ok(source_number));
                assert_eq!(editor.paragraph_style(saved, paragraph), Ok(styles[0]));
                assert_eq!(editor.paragraph_style(saved, neighbor), Ok(styles[1]));
                assert_eq!(editor.paragraph(saved, paragraph), Ok("한🙂글"));
                assert_eq!(editor.paragraph(saved, neighbor), Ok("번호 원본"));
            };
            verify(&mut editor, "applied", copied, count + 1);
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo", None, count);
            command(hwnd, MenuCommand::Redo);
            verify(&mut editor, "redo", copied, count + 1);
            assert!(std::fs::read(input).unwrap() == bytes);
        }
    });
}

#[test]
fn native_basic_numbering_creates_one_definition_and_applies_it_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, Paragraph, ParagraphAlignment, ParagraphNumbering, TextPosition};

    fn change_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("BasicNumbering", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..paragraph };
        let at = TextPosition { paragraph, byte: 0 };
        let blank = editor.create_document().unwrap();
        let style = editor.paragraph_style_declarations(blank).unwrap().into_iter()
            .find(|(_, name)| name == "본문").unwrap().0;
        let text = editor.paste_body(blank, at, at, "한🙂글\n기존 목록").unwrap().version;
        let text = editor.set_paragraph_style(text, neighbor, style).unwrap();
        let text = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
        let old_number = Some(ParagraphNumbering { definition_id: 1, level: 0 });
        let fixture = editor.set_paragraph_numbering(text, neighbor, old_number).unwrap();
        let submit = |value| answer_single_line_dialog(&window, MenuCommand::CreateBasicNumbering, "새 기본 문단 번호", value);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("basic-number-source.{ext}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let source = editor.open_file(input.clone()).unwrap();
            let count = editor.paragraph_numbering_definition_count(source).unwrap();
            let current_style = editor.paragraph_style(source, paragraph).unwrap();
            let new_number = Some(ParagraphNumbering { definition_id: count + 1, level: 0 });
            assert_eq!(editor.basic_numbering_is_supported(source, neighbor), Ok(false));
            state.open_document_path(hwnd, input.clone());
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            submit(None);
            submit(Some("2:1:0"));
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);
            drive_single_line_dialog(&window, MenuCommand::CreateBasicNumbering, "새 기본 문단 번호", Some("2:1:23"), Some(change_selection));
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            submit(Some("2:1:23"));
            let applied = version();
            assert_eq!(applied.revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            command(hwnd, MenuCommand::CreateBasicNumbering);
            assert_eq!(version(), applied);
            let verify = |editor: &mut jueony_editor_native::Jueony, label, expected, definition_count| {
                let output = scratch.path().join(format!("basic-number-{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph_numbering_definition_count(saved), Ok(definition_count));
                assert_eq!(editor.paragraph_numbering(saved, paragraph), Ok(expected));
                assert_eq!(editor.paragraph_numbering(saved, neighbor), Ok(old_number));
                assert_eq!(editor.paragraph_style(saved, paragraph), Ok(current_style));
                assert_eq!(editor.paragraph_style(saved, neighbor), Ok(style));
                assert_eq!(editor.paragraph_alignment(saved, paragraph), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.paragraph(saved, paragraph), Ok("한🙂글"));
                assert_eq!(editor.paragraph(saved, neighbor), Ok("기존 목록"));
            };
            verify(&mut editor, "applied", new_number, count + 1);
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo", None, count);
            command(hwnd, MenuCommand::Redo);
            verify(&mut editor, "redo", new_number, count + 1);
            assert!(std::fs::read(input).unwrap() == bytes);
        }
    });
}

#[test]
fn native_paragraph_outline_uses_saved_section_definition_in_both_formats() {
    use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ParagraphAlignment, ParagraphNumbering, TextPosition};

    fn change_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    on_test_desktop("ParagraphOutline", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..paragraph };
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph, byte: 0 };
        let text = editor.paste_body(blank, at, at, "한🙂글\n사용자 번호이웃 구역").unwrap().version;
        let split = editor.insert_section_break(text, TextPosition { paragraph: neighbor, byte: "사용자 번호".len() }).unwrap();
        let remote = split.caret.paragraph;
        assert_eq!(remote.section, 1);
        let (text, remote_style) = editor.create_paragraph_style(split.version, 0, "이웃 구역 합성 스타일").unwrap();
        let text = editor.set_paragraph_style(text, remote, remote_style).unwrap();
        let text = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
        let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
        let fixture = editor.set_paragraph_numbering(text, neighbor, numbering).unwrap();
        let submit = |value| answer_single_line_dialog(&window, MenuCommand::ParagraphOutline, "문단 개요 수준", value);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("outline-source.{ext}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let source = editor.open_file(input.clone()).unwrap();
            let original = editor.paragraph_outline(source, paragraph).unwrap();
            let style = editor.paragraph_style(source, paragraph).unwrap();
            assert!(original.supports_level(1));
            // A011: the numbered neighbor reads as having no outline level; setting one stays refused.
            let listed = editor.paragraph_outline(source, neighbor).unwrap();
            assert_eq!((listed.level, listed.definition_id), (None, original.definition_id));
            assert_eq!(editor.set_paragraph_outline(source, neighbor, Some(1)), Err(DocumentError::Unsupported));
            let stale = editor.open_document(&bytes).unwrap();
            let current = editor.set_paragraph_outline(stale, paragraph, Some(1)).unwrap();
            assert_eq!(editor.set_paragraph_outline(stale, paragraph, None), Err(DocumentError::StaleVersion));
            assert_eq!(editor.paragraph_outline(current, paragraph).unwrap().level, Some(1));
            state.open_document_path(hwnd, input.clone());
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            submit(None);
            submit(Some("8"));
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);
            drive_single_line_dialog(&window, MenuCommand::ParagraphOutline, "문단 개요 수준", Some("2"), Some(change_selection));
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            assert_eq!(selection(), selected);
            submit(Some("2"));
            let applied = version();
            assert_eq!(applied.revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            submit(Some("2"));
            assert_eq!(version(), applied);
            let verify = |editor: &mut jueony_editor_native::Jueony, label, level| {
                let output = scratch.path().join(format!("outline-{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = editor.open_file(output).unwrap();
                let outline = editor.paragraph_outline(saved, paragraph).unwrap();
                assert_eq!(outline.definition_id, original.definition_id);
                assert_eq!(outline.level, level);
                assert_eq!(editor.paragraph_style(saved, paragraph), Ok(style));
                assert_eq!(editor.paragraph_alignment(saved, paragraph), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.paragraph(saved, paragraph), Ok("한🙂글"));
                assert_eq!(editor.paragraph(saved, neighbor), Ok("사용자 번호"));
                assert_eq!(editor.paragraph_numbering(saved, neighbor), Ok(numbering));
                assert_eq!(editor.paragraph(saved, remote), Ok("이웃 구역"));
                assert_eq!(editor.paragraph_style(saved, remote), Ok(remote_style));
                assert_eq!(editor.paragraph_outline(saved, remote), editor.paragraph_outline(source, remote));
                assert_eq!(editor.paragraph_numbering_definition_count(saved), editor.paragraph_numbering_definition_count(source));
            };
            verify(&mut editor, "applied", Some(1));
            submit(Some("0"));
            assert_eq!(version().revision, applied.revision + 1);
            assert_eq!(selection(), selected);
            verify(&mut editor, "cleared", None);
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo-clear", Some(1));
            command(hwnd, MenuCommand::Undo);
            verify(&mut editor, "undo-apply", None);
            command(hwnd, MenuCommand::Redo);
            verify(&mut editor, "redo-apply", Some(1));
            assert!(std::fs::read(input).unwrap() == bytes);
        }
    });
}

#[test]
fn native_paragraph_numbering_dialog_applies_and_clears_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, Paragraph, ParagraphAlignment, ParagraphNumbering, ReplaceText, TextRange};

    on_test_desktop("ParagraphNumbering", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let text = "한🙂글";
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
        }).unwrap();
        let version = editor.set_paragraph_alignment(version, paragraph, ParagraphAlignment::Center).unwrap();
        let style = editor.paragraph_style(version, paragraph).unwrap();
        let geometry = editor.paragraph_geometry(version, paragraph).unwrap();
        assert!(editor.paragraph_numbering_definition_count(version).unwrap() >= 1);
        let input = scratch.path().join("source.hwp");
        std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
        state.open_document_path(hwnd, input);
        shortcut(state, hwnd, VK_RIGHT.0, false, false);
        shortcut(state, hwnd, VK_RIGHT.0, false, false);
        shortcut(state, hwnd, VK_LEFT.0, false, true);
        let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
        let selected = selection();
        assert_eq!((selected.start, selected.end), (1, 3));
        let revision = || state.preview.borrow().page_with_version().unwrap().0;
        let before = revision();
        let submit = |value| answer_single_line_dialog(
            &window, MenuCommand::ParagraphNumbering, "문단 번호 설정", value,
        );
        submit(None);
        submit(Some("65535:8"));
        assert_eq!(revision(), before);
        assert_eq!(selection(), selected);
        assert!(state.preview.borrow().notice().unwrap().contains("수준"));
        submit(Some("1:1"));
        let applied = revision();
        assert_eq!(applied.revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
        assert_eq!(selection(), selected);
        submit(Some("1:1"));
        assert_eq!(revision(), applied);
        submit(None);
        assert_eq!(revision(), applied);
        let numbered = Some(ParagraphNumbering { definition_id: 1, level: 0 });
        let verify = |editor: &mut jueony_editor_native::Jueony, label: &str, expected| {
            for extension in ["hwp", "hwpx"] {
                let output = scratch.path().join(format!("{label}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph_numbering(reopened, paragraph), Ok(expected));
                assert_eq!(editor.paragraph(reopened, paragraph), Ok(text));
                assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(style));
                assert_eq!(editor.paragraph_geometry(reopened, paragraph), Ok(geometry));
                assert_eq!(editor.paragraph_alignment(reopened, paragraph), Ok(ParagraphAlignment::Center));
            }
        };
        verify(&mut editor, "numbered", numbered);
        submit(Some("0"));
        assert_eq!(revision().revision, applied.revision + 1);
        assert_eq!(selection(), selected);
        verify(&mut editor, "cleared", None);
        command(hwnd, MenuCommand::Undo);
        verify(&mut editor, "undo-clear", numbered);
        command(hwnd, MenuCommand::Undo);
        verify(&mut editor, "undo-apply", None);
    });
}

#[test]
fn native_startup_view_backup_menu_preserves_cancelled_existing_and_damaged_files() {
    on_worker_desktop("native_startup_view_backup_menu_preserves_cancelled_existing_and_damaged_files", || {
        use crate::file_dialog::VIEW_BACKUP_REQUEST;
        use jueony_editor_native::view_preferences::ZoomPercent;
        let window = Window::create().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let store = ViewPreferencesStore::open(&profile.ensure().unwrap()).unwrap();
        let source = scratch.path().join("보기 백업.json");
        let value = ViewPreferences::Percent(ZoomPercent::new(175).unwrap());
        store.save(&store.load().unwrap(), value).unwrap();
        window.state.load_view_profile(profile);
        let invoke = |menu, path: &std::path::Path, cancel| {
            VIEW_BACKUP_REQUEST.set(Some((path.to_path_buf(), cancel)));
            command(window.hwnd, menu);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };
        invoke(MenuCommand::ExportStartupView, &source, true);
        assert!(!source.exists());
        invoke(MenuCommand::ExportStartupView, &source, false);
        let backup = std::fs::read(&source).unwrap();
        assert_eq!(backup, store.export_startup_view().unwrap());
        let existing = scratch.path().join("기존.json");
        std::fs::write(&existing, b"existing").unwrap();
        invoke(MenuCommand::ExportStartupView, &existing, false);
        assert_eq!(std::fs::read(&existing).unwrap(), b"existing");
        store.save(&store.load().unwrap(), ViewPreferences::ActualSize).unwrap();
        invoke(MenuCommand::ImportStartupView, &source, true);
        assert_eq!(store.load().unwrap().value(), Some(ViewPreferences::ActualSize));
        invoke(MenuCommand::ImportStartupView, &existing, false);
        assert_eq!(store.load().unwrap().value(), Some(ViewPreferences::ActualSize));
        for (extension, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/win32-point-memo.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/win32-point-memo.hwpx").as_slice()),
        ] {
            let path = scratch.path().join(format!("document.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            window.state.open_document_path(window.hwnd, path.clone());
            window.state.view.set(View::from_preference(ViewPreferences::ActualSize));
            store.save(&store.load().unwrap(), ViewPreferences::ActualSize).unwrap();
            let preview_before = window.state.preview.borrow().page_with_version().unwrap().0;
            let text = window.state.preview.borrow().paragraph_snapshot().unwrap().text.to_owned();
            assert_eq!(text, "가😀나다");

            invoke(MenuCommand::ImportStartupView, &source, false);
            assert_eq!(store.load().unwrap().value(), Some(value));
            assert_eq!(window.state.startup_view.get().preference(), value);
            assert_eq!(window.state.view.get().preference(), ViewPreferences::ActualSize);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.page_with_version().unwrap().0, preview_before);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, text);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        drop(window);
        let fresh = Window::create().unwrap();
        fresh.state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        assert_eq!(fresh.state.view.get().preference(), value);
        assert_eq!(std::fs::read(source).unwrap(), backup);
    });
}

const VIEW_RESTART_PROFILE: &str = "JUEONY_G111_SYNTHETIC_PROFILE";

#[test]
fn native_startup_view_rejects_source_replacement_during_approval() {
    use crate::file_dialog::{AFTER_VIEW_BACKUP_APPROVAL, VIEW_BACKUP_REQUEST};
    use jueony_editor_native::view_preferences::ZoomPercent;
    use std::{fs, process::Command, rc::Rc};

    on_worker_desktop("native_startup_view_rejects_source_replacement_during_approval", || {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let store = ViewPreferencesStore::open(&profile.ensure().unwrap()).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(profile);
        let hwnd = window.hwnd;
        let source = scratch.path().join("approved.json");
        let competing = scratch.path().join("competing.json");
        let document = scratch.path().join("original.hwp");
        let original = include_bytes!("../tests/fixtures/win32-point-memo.hwp");
        fs::write(&document, original).unwrap();
        state.open_document_path(hwnd, document.clone());
        let a = br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"percent","percent":175}}"#;
        let approved = ViewPreferences::Percent(ZoomPercent::new(175).unwrap());
        for b in [
            br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"actual_size"}}"#.as_slice(),
            br#"{"format":"jueony-startup-view","version":9,"view":{"mode":"actual_size"}}"#,
        ] {
            store.save(&store.load().unwrap(), ViewPreferences::FitPage).unwrap();
            let current_view = state.view.get().preference();
            fs::write(&source, a).unwrap();
            fs::write(&competing, b).unwrap();
            let result = Rc::new(RefCell::new(None));
            let observed = result.clone();
            let (source_path, competing_path) = (source.clone(), competing.clone());
            AFTER_VIEW_BACKUP_APPROVAL.replace(Some(Box::new(move || {
                // Windows PowerShell 5.1 is on every Windows; PowerShell 7 (`pwsh.exe`) is not,
                // and without it the spawn failed. 5.1 has no overwriting `File.Move`, so the
                // replacing move calls `MoveFileExW` with MOVEFILE_REPLACE_EXISTING, as that
                // overload does. The declaration goes through the environment so the command
                // line holds no double quotes, and 5.1 may wrap a .NET error in another one.
                const NATIVE: &str = "[DllImport(\"kernel32.dll\", CharSet = CharSet.Unicode, SetLastError = true)] \
                    public static extern bool MoveFileExW(string from, string to, int flags);";
                let code = r#"
                    $ErrorActionPreference='Stop'
                    try {
                        [IO.File]::WriteAllBytes($env:G034_APPROVED, [IO.File]::ReadAllBytes($env:G034_COMPETING))
                        exit 9
                    } catch {
                        $failure = $_.Exception
                        if ($failure.InnerException) { $failure = $failure.InnerException }
                        if (($failure.HResult -band 65535) -ne 32) { throw }
                    }
                    Add-Type -Namespace G034 -Name Native -MemberDefinition $env:G034_NATIVE
                    if ([G034.Native]::MoveFileExW($env:G034_COMPETING, $env:G034_APPROVED, 1)) { exit 8 }
                    $moveError = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
                    if ($moveError -notin @(5, 32)) { throw ('MoveFileExW failed with ' + $moveError) }
                    exit 0
                "#;
                let output = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", code])
                    .env("G034_APPROVED", &source_path).env("G034_COMPETING", &competing_path)
                    .env("G034_NATIVE", NATIVE).output();
                observed.replace(Some(output));
            })));
            VIEW_BACKUP_REQUEST.set(Some((source.clone(), false)));
            command(hwnd, MenuCommand::ImportStartupView);
            assert!(AFTER_VIEW_BACKUP_APPROVAL.with_borrow(Option::is_none));
            let output = result.take().unwrap().unwrap();
            assert!(output.status.success(), "{:?}: {}", output.status, String::from_utf8_lossy(&output.stderr));
            assert_eq!(store.load().unwrap().value(), Some(approved));
            assert_eq!(state.view.get().preference(), current_view);
            assert_eq!(fs::read(&source).unwrap(), a);
            assert_eq!(fs::read(&competing).unwrap(), b);
            assert_eq!(fs::read(&document).unwrap(), original);
        }
        fs::rename(&source, scratch.path().join("released.json")).unwrap();
    });
}

const G025_PROFILE: &str = "JUEONY_G025_SYNTHETIC_PROFILE";
const G025_RESTART: &str = "window::window_tabs_test::g025_restart_probe";

#[test]
fn g025_native_zoom_modes_round_trip() {
    on_worker_desktop("g025_native_zoom_modes_round_trip", || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "원래 업무" }).unwrap();
        let owner = workspaces.state().active_workspace().unwrap();
        let first = scratch.path().join("first.hwp");
        let second = scratch.path().join("second.hwpx");
        let first_bytes = include_bytes!("../tests/fixtures/win32-point-memo.hwp");
        let second_bytes = include_bytes!("../tests/fixtures/win32-point-memo.hwpx");
        std::fs::write(&first, first_bytes).unwrap();
        std::fs::write(&second, second_bytes).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile.clone());
        state.open_document_path(hwnd, first.clone());
        command(hwnd, MenuCommand::FitPage);
        g025_assert_geometry(state, ViewPreferences::FitPage);
        command(hwnd, MenuCommand::FitWidth);
        g025_assert_geometry(state, ViewPreferences::FitWidth);
        assert!(state.create_document_tab(hwnd, Some(second.clone())));
        for zoom in [85, 175] {
            let pref = g025_percent(zoom);
            state.change_view(hwnd, |view, _, _, _| *view = View::from_preference(pref));
            g025_assert_geometry(state, pref);
        }
        let startup = ViewPreferencesStore::open(&profile.ensure().unwrap()).unwrap();
        let existing = startup.load().unwrap();
        let saved = startup.save(&existing, ViewPreferences::FitPage).unwrap();
        let backup = br#"{"format":"jueony-startup-view","version":99,"view":{"mode":"fit_width"}}"#;
        assert!(matches!(startup.import_startup_view(&saved, backup),
            Err(jueony_editor_native::view_preferences::ViewPreferencesError::UnsupportedSchema(99))));
        assert_eq!(startup.load().unwrap().value(), Some(ViewPreferences::FitPage));
        let roundtrip = startup.export_startup_view().unwrap();
        assert_eq!(startup.import_startup_view(&saved, &roundtrip).unwrap().value(), Some(ViewPreferences::FitPage));
        shortcut(state, hwnd, VK_TAB.0, true, true);
        g025_assert_geometry(state, ViewPreferences::FitWidth);
        shortcut(state, hwnd, VK_TAB.0, true, false);
        g025_assert_geometry(state, g025_percent(175));
        unsafe { SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0))) };
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        drop(window);
        assert_eq!(std::fs::read(&first).unwrap(), first_bytes);
        assert_eq!(std::fs::read(&second).unwrap(), second_bytes);

        // Replace the HWP entry with independent, valid HWP bytes. View mode
        // is scoped to path and workspace, while content identity is separate.
        let parked = scratch.path().join("previous.hwp");
        std::fs::rename(&first, &parked).unwrap();
        let mut editor = jueony_editor_native::open();
        let empty = editor.create_document().unwrap();
        editor.save_new_file(empty, first.clone()).unwrap();
        assert_ne!(std::fs::read(&first).unwrap(), first_bytes);
        let owned_workspace = WorkspaceStore::open(&workspace_path).unwrap();
        assert_eq!(owned_workspace.state().active_workspace(), Some(owner));
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", G025_RESTART, "--nocapture"])
            .env(G025_PROFILE, scratch.path()).output().unwrap();
        assert!(child.status.success(), "{} {}", String::from_utf8_lossy(&child.stdout), String::from_utf8_lossy(&child.stderr));
        assert_eq!(std::fs::read(parked).unwrap(), first_bytes);
        assert_eq!(std::fs::read(second).unwrap(), second_bytes);
    });
}

fn g025_percent(value: u16) -> ViewPreferences {
    ViewPreferences::Percent(jueony_editor_native::view_preferences::ZoomPercent::new(value).unwrap())
}

#[test]
fn s015_native_zoom_menu_accepts_exact_percent_and_preserves_cancel() {
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow, IDOK, SetDlgItemTextW};

    unsafe extern "system" fn answer(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), w!("확대율 지정")) }) else { return };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
        let (text, button) = match timer {
            1861 => (w!("173"), IDOK),
            1862 => (w!("301"), IDOK),
            _ => (w!("15"), IDCANCEL),
        };
        unsafe {
            if SetDlgItemTextW(dialog, 610, text).is_err() { return; }
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
        }
    }

    on_worker_desktop("s015_native_zoom_menu_accepts_exact_percent_and_preserves_cancel", || {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        for (extension, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/win32-point-memo.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/win32-point-memo.hwpx").as_slice()),
        ] {
            let path = scratch.path().join(format!("zoom.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            state.load_view_profile(profile.clone());
            state.open_document_path(hwnd, path.clone());
            command(hwnd, MenuCommand::FitWidth);
            let version = state.preview.borrow().document_version();
            for timer in [1861, 1862, 1863] {
                assert_ne!(unsafe { SetTimer(Some(hwnd), timer, 15, Some(answer)) }, 0);
                command(hwnd, MenuCommand::SetZoomPercent);
                assert!(unsafe { KillTimer(Some(hwnd), timer) }.is_err());
                g025_assert_geometry(state, g025_percent(173));
                assert_eq!(state.preview.borrow().document_version(), version);
            }
            command(hwnd, MenuCommand::FitPage);
            g025_assert_geometry(state, ViewPreferences::FitPage);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn s014_s015_native_zoom_limits_and_corrupt_document_view() {
    on_worker_desktop("s014_s015_native_zoom_limits_and_corrupt_document_view", || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        for (extension, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/win32-point-memo.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/win32-point-memo.hwpx").as_slice()),
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let settings = profile.ensure().unwrap();
            let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            WorkspaceStore::open(&directory).unwrap()
                .apply(WorkspaceCommand::CreateWorkspace { name: "보기 한계 검사" }).unwrap();
            let workspace = WorkspaceStore::open(&directory).unwrap().state().active_workspace().unwrap();
            let path = scratch.path().join(format!("source.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            state.load_view_profile(profile.clone());
            state.open_document_path(hwnd, path.clone());
            let version = state.preview.borrow().document_version();
            let wheel = |delta: i16| unsafe {
                SendMessageW(hwnd, WM_MOUSEWHEEL, Some(WPARAM((usize::from(delta as u16) << 16) | MK_CONTROL)), None);
            };
            command(hwnd, MenuCommand::ActualSize);
            assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
            for _ in 0..32 { wheel(-120); }
            g025_assert_geometry(state, g025_percent(15));
            // Ctrl+Num +/- are Hangul's 한 수준 감소·증가 in the body; Ctrl+- and the menu zoom.
            shortcut(state, hwnd, VK_OEM_MINUS.0, true, false);
            g025_assert_geometry(state, g025_percent(15));
            for _ in 0..32 { command(hwnd, MenuCommand::ZoomIn); }
            g025_assert_geometry(state, g025_percent(300));
            wheel(120);
            g025_assert_geometry(state, g025_percent(300));
            assert_eq!(state.preview.borrow().document_version(), version);
            state.persist_document_view();
            let (canonical, _) = state.preview.borrow().view_source().unwrap();
            let store = ViewPreferencesStore::open_document(&settings, workspace, &canonical).unwrap();
            assert_eq!(store.load().unwrap().document_state().unwrap().view, g025_percent(300));
            let mut snapshots = std::fs::read_dir(&settings).unwrap().map(|entry| entry.unwrap().path()).filter(|path| {
                path.extension().is_some_and(|ext| ext == "json")
                    && path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("document-view-"))
            });
            let snapshot = snapshots.next().expect("document view was not saved");
            assert!(snapshots.next().is_none());
            drop(window);

            let corrupt = br#"{"version":1,"view":"#;
            std::fs::write(&snapshot, corrupt).unwrap();
            assert!(matches!(store.load(), Err(jueony_editor_native::view_preferences::ViewPreferencesError::CorruptSnapshot)));
            let reopened = Window::create().unwrap();
            reopened.state.load_view_profile(profile);
            reopened.state.open_document_path(reopened.hwnd, path.clone());
            assert_eq!(reopened.state.preview.borrow().file_path(), Some(path.as_path()));
            g025_assert_geometry(&reopened.state, ViewPreferences::FitPage);
            reopened.state.persist_document_view();
            unsafe { SendMessageW(reopened.hwnd, WM_CLOSE, None, None); }
            assert!(!unsafe { IsWindow(Some(reopened.hwnd)).as_bool() });
            // R14: opening the document moved the unreadable record aside with its bytes, so the
            // document's view is saved again in a fresh record at the same place.
            let aside_prefix = format!("{}.damaged-", snapshot.file_name().unwrap().to_string_lossy());
            let aside: Vec<_> = std::fs::read_dir(&settings).unwrap().map(|entry| entry.unwrap().path())
                .filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&aside_prefix)))
                .collect();
            assert_eq!(aside.len(), 1, "{aside:?}");
            assert_eq!(std::fs::read(&aside[0]).unwrap(), corrupt.as_slice());
            assert_eq!(store.load().unwrap().document_state().unwrap().view, ViewPreferences::FitPage);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

fn g025_assert_geometry(state: &WindowState, mode: ViewPreferences) {
    let view = state.view.get();
    assert_eq!(view.preference(), mode);
    let sheet = state.preview.borrow().sheet();
    let scaled = |pixels: (f32, f32), dpi: f32| {
        view.page(pixels.0 * 96.0 / dpi, pixels.1 * 96.0 / dpi, sheet).zoom
    };
    let wide = scaled((1000.0, 550.0), 96.0);
    let narrow = scaled((750.0, 550.0), 144.0);
    match mode {
        ViewPreferences::FitPage => {
            assert!(narrow < wide);
            assert!(wide * sheet.height <= 550.0 - crate::page::STATUS_HEIGHT);
        }
        ViewPreferences::FitWidth => {
            assert!(narrow < wide);
            assert!((wide * sheet.width - 952.0).abs() < 0.01);
            assert!((narrow * sheet.width - 452.0).abs() < 0.01);
            assert!(wide * sheet.height > 550.0);
        }
        ViewPreferences::Percent(value) => {
            assert_eq!(wide, f32::from(value.get()) / 100.0);
            assert_eq!(wide, narrow);
        }
        ViewPreferences::ActualSize => unreachable!(),
    }
}

#[test]
fn g025_restart_probe() {
    if std::env::var_os(G025_PROFILE).is_none() { return; }
    on_worker_desktop(G025_RESTART, || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let root = PathBuf::from(std::env::var_os(G025_PROFILE).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        g025_assert_geometry(state, ViewPreferences::FitPage);
        let first = root.join("first.hwp");
        let second = root.join("second.hwpx");
        state.open_document_path(hwnd, first.clone());
        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "");
        g025_assert_geometry(state, ViewPreferences::FitWidth);
        assert!(state.create_document_tab(hwnd, Some(second.clone())));
        g025_assert_geometry(state, g025_percent(175));
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap();
        state.open_document_path(hwnd, first);
        g025_assert_geometry(state, ViewPreferences::FitPage);
    });
}
const VIEW_RESTART_PROBE: &str = "window::window_tabs_test::startup_view_modes_restart_probe";

fn document_focus_menu_checked(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, MF_BYCOMMAND, MF_CHECKED};

    let flags = unsafe { GetMenuState(crate::document_menu::document_menu(hwnd), MenuCommand::DocumentFocusView as u32, MF_BYCOMMAND) };
    assert_ne!(flags, u32::MAX);
    flags & MF_CHECKED.0 != 0
}

#[test]
fn startup_view_modes_preserve_open_tabs_and_restart_after_backup() {
    on_worker_desktop("startup_view_modes_preserve_open_tabs_and_restart_after_backup", || {
        use crate::file_dialog::{AFTER_VIEW_BACKUP_APPROVAL, VIEW_BACKUP_REQUEST};
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let settings = profile.ensure().unwrap();
        let pane_settings = settings.join("chat-pane-view-v1.txt");
        let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspace_store = WorkspaceStore::open(&workspaces).unwrap();
        workspace_store.apply(WorkspaceCommand::CreateWorkspace { name: "시작 보기 검사" }).unwrap();
        let workspace = workspace_store.state().active_workspace().unwrap();
        let chat = workspace_store.state().workspace(workspace).unwrap().active_thread();
        workspace_store.append_exchange(workspace, chat, workspace_store.state().revision(),
            "합성 질문", "합성 답변").unwrap();
        let macros = profile.with_area(ProfileArea::MacroDefinitions).ensure().unwrap();
        MacroStore::open(&macros).unwrap().save(workspace, "유지할 정의", "원문", "대체").unwrap();
        let workspace_path = workspaces.join("workspaces.json");
        let macro_path = macros.join(format!("macro-definitions-{}.json", workspace.get()));
        let first = scratch.path().join("first.hwp");
        let second = scratch.path().join("second.hwpx");
        let first_bytes = include_bytes!("../tests/fixtures/win32-point-memo.hwp");
        let second_bytes = include_bytes!("../tests/fixtures/win32-point-memo.hwpx");
        std::fs::write(&first, first_bytes).unwrap();
        std::fs::write(&second, second_bytes).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile.clone());
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        state.open_document_path(hwnd, first.clone());
        command(hwnd, MenuCommand::FitPage);
        command(hwnd, MenuCommand::SaveStartupView);
        let backup = scratch.path().join("fit.json");
        let transfer = |menu, path: &std::path::Path| {
            VIEW_BACKUP_REQUEST.set(Some((path.to_path_buf(), false)));
            command(hwnd, menu);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };
        transfer(MenuCommand::ExportStartupView, &backup);
        let backup_bytes = std::fs::read(&backup).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&backup_bytes).unwrap(),
            serde_json::json!({"format": "jueony-startup-view", "version": 1, "view": {"mode": "fit_page"}}));
        assert!(!document_focus_menu_checked(hwnd));

        assert!(state.create_document_tab(hwnd, Some(second.clone())));
        command(hwnd, MenuCommand::ActualSize);
        command(hwnd, MenuCommand::SaveStartupView);
        command(hwnd, MenuCommand::DocumentFocusView);
        assert!(document_focus_menu_checked(hwnd));
        let pane_bytes = std::fs::read(&pane_settings).unwrap();
        let startup_settings = settings.join("view-preferences.json");
        let startup_bytes = std::fs::read(&startup_settings).unwrap();
        let second_version = state.preview.borrow().page_with_version().unwrap().0;
        let active_tab = state.active_document_tab().unwrap();
        let workspace_bytes = std::fs::read(&workspace_path).unwrap();
        let macro_bytes = std::fs::read(&macro_path).unwrap();
        let future = scratch.path().join("future.json");
        let future_bytes = br#"{"format":"jueony-startup-view","version":9,"view":{"mode":"spread"},"panes":["navigator"]}"#;
        std::fs::write(&future, future_bytes).unwrap();
        AFTER_VIEW_BACKUP_APPROVAL.replace(Some(Box::new(|| {})));
        transfer(MenuCommand::ImportStartupView, &future);
        assert!(AFTER_VIEW_BACKUP_APPROVAL.with_borrow(Option::is_none));
        assert_eq!(state.preview.borrow().notice(), Some("이 버전의 보기 설정 파일을 열 수 없습니다."));
        assert_eq!(state.active_document_tab(), Some(active_tab));
        assert_eq!(state.preview.borrow().file_path(), Some(second.as_path()));
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, second_version);
        assert_eq!(state.startup_view.get().preference(), ViewPreferences::ActualSize);
        assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
        assert_eq!(std::fs::read(&startup_settings).unwrap(), startup_bytes);
        assert_eq!(std::fs::read(&workspace_path).unwrap(), workspace_bytes);
        assert_eq!(std::fs::read(&macro_path).unwrap(), macro_bytes);
        assert_eq!(WorkspaceStore::open(&workspaces).unwrap().state(), workspace_store.state());
        assert_eq!(std::fs::read(&future).unwrap(), future_bytes);
        let unrelated = scratch.path().join("unrelated-view.json");
        let unrelated_bytes = br#"{"format":"jueony-startup-view","version":1,"view":{"mode":"fit_page"},"document_focus":false,"style_window":{"visible":true}}"#;
        std::fs::write(&unrelated, unrelated_bytes).unwrap();
        transfer(MenuCommand::ImportStartupView, &unrelated);
        assert_eq!(state.startup_view.get().preference(), ViewPreferences::ActualSize);
        assert_eq!(std::fs::read(&startup_settings).unwrap(), startup_bytes);
        assert_eq!(std::fs::read(&unrelated).unwrap(), unrelated_bytes);
        assert!(document_focus_menu_checked(hwnd));
        transfer(MenuCommand::ImportStartupView, &backup);
        assert_eq!(state.startup_view.get().preference(), ViewPreferences::FitPage);
        assert!(document_focus_menu_checked(hwnd));
        assert_eq!(std::fs::read(&pane_settings).unwrap(), pane_bytes);
        assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, second_version);
        shortcut(state, hwnd, VK_TAB.0, true, true);
        assert_eq!(state.preview.borrow().file_path(), Some(first.as_path()));
        assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
        shortcut(state, hwnd, VK_TAB.0, true, false);
        assert_eq!(state.preview.borrow().file_path(), Some(second.as_path()));
        assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
        unsafe { SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0))) };
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        drop(window);

        // A non-fallback default makes the restart probe detect a missed profile read.
        let startup = ViewPreferencesStore::open(&settings).unwrap();
        startup.save(&startup.load().unwrap(), ViewPreferences::FitWidth).unwrap();
        let restart_startup_bytes = std::fs::read(&startup_settings).unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", VIEW_RESTART_PROBE, "--nocapture"])
            .env(VIEW_RESTART_PROFILE, scratch.path())
            .output().unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&child.stderr));
        assert_eq!(std::fs::read(backup).unwrap(), backup_bytes);
        assert_eq!(std::fs::read(startup_settings).unwrap(), restart_startup_bytes);
        assert_eq!(std::fs::read(pane_settings).unwrap(), pane_bytes);
        assert_eq!(std::fs::read(first).unwrap(), first_bytes);
        assert_eq!(std::fs::read(second).unwrap(), second_bytes);
    });
}

#[test]
fn startup_view_modes_restart_probe() {
    if std::env::var_os(VIEW_RESTART_PROFILE).is_none() {
        return;
    }
    on_worker_desktop(VIEW_RESTART_PROBE, || {
        let root = PathBuf::from(std::env::var_os(VIEW_RESTART_PROFILE).unwrap());
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        state.restore_chat_pane_view(hwnd);
        assert!(document_focus_menu_checked(hwnd));
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        assert_eq!(state.view.get().preference(), ViewPreferences::FitWidth);
        state.open_document_path(hwnd, root.join("first.hwp"));
        assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
        assert!(state.view.get().page(400.0, 400.0, state.preview.borrow().sheet()).zoom < 1.0);
        assert!(state.create_document_tab(hwnd, Some(root.join("second.hwpx"))));
        assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
        assert_eq!(state.view.get().page(400.0, 400.0, state.preview.borrow().sheet()).zoom, 1.0);
        assert!(state.create_document_tab(hwnd, None));
        assert_eq!(state.view.get().preference(), ViewPreferences::FitWidth);
    });
}

#[test]
fn native_story_range_and_body_return_restore_in_both_formats() {
    use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETSEL};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_ENABLEDPOPUP, IDOK, KillTimer, SetTimer};
    thread_local! { static STORY_RANGE: Cell<Option<usize>> = const { Cell::new(None) }; }
    thread_local! { static STORY_TICKS: Cell<u32> = const { Cell::new(0) }; }
    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }).ok().filter(|popup| *popup != owner)
            else { return };
        let Ok(edit) = (unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(popup), 610) }) else { return };
        let mut start = 0u32;
        let mut end = 0u32;
        unsafe { SendMessageW(edit, EM_GETSEL, Some(WPARAM((&mut start as *mut u32) as usize)),
            Some(LPARAM((&mut end as *mut u32) as isize))) };
        let range = start as usize | ((end as usize) << 16);
        if STORY_RANGE.get().is_some() && range == 0 && STORY_TICKS.get() < 25 {
            STORY_TICKS.set(STORY_TICKS.get() + 1);
            return;
        }
        let _ = unsafe { KillTimer(Some(owner), timer) };
        if STORY_RANGE.get().is_none() {
            unsafe {
                let _ = SetFocus(Some(edit));
                SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(1)));
            }
        }
        STORY_RANGE.set(Some(range));
        unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None) };
    }
    on_test_desktop("StorySelection", |_| {
        use jueony_editor_native::{Paragraph, TextPosition};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 서식" }).unwrap();
        for (ext, bytes) in [
            ("hwp", include_bytes!("../tests/fixtures/story.hwp").as_slice()),
            ("hwpx", include_bytes!("../tests/fixtures/story.hwpx").as_slice()),
        ] {
            let path = scratch.path().join(format!("story.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            let open = || {
                use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_QUIT};
                let mut quit = MSG::default();
                // Destroying a test window posts WM_QUIT to this shared test thread.
                while unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool() {}
                let window = Window::create().unwrap();
                window.state.enable_document_tabs(window.hwnd).unwrap();
                window.state.load_view_profile(profile.clone());
                window.state.open_document_path(window.hwnd, path.clone());
                let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
                window
            };
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                let body = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "본문".len() };
                let first = open();
                first.state.preview.borrow_mut().return_from_story(body);
                STORY_RANGE.set(None);
                assert_ne!(unsafe { SetTimer(Some(first.hwnd), 191, 20, Some(drive)) }, 0);
                first.state.edit_header_footer(first.hwnd, kind);
                assert!(STORY_RANGE.get().is_some());
                drop(first);
                let second = open();
                let owner = second.state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap().1;
                let saved = second.state.restored_story_selection(owner).expect("saved story selection");
                assert_eq!((saved.anchor, saved.focus), (0, 3));
                STORY_TICKS.set(0);
                assert_ne!(unsafe { SetTimer(Some(second.hwnd), 192, 20, Some(drive)) }, 0);
                second.state.edit_header_footer(second.hwnd, kind);
                assert_eq!(STORY_RANGE.get(), Some(1 << 16));
                assert_eq!(second.state.preview.borrow().text_snapshot().unwrap().caret, body.byte);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
    });
}

const STORY_RESTART_ROOT: &str = "JUEONY_G099_SYNTHETIC_ROOT";
const STORY_RESTART_PROBE: &str = "window::window_tabs_test::story_selection_restart_probe";

fn story_selection_cases() -> [(MenuCommand, HeaderFooterKind, (usize, usize), (usize, usize), &'static str, &'static [u8]); 6] {
    let hwp = include_bytes!("../tests/fixtures/story.hwp");
    let hwpx = include_bytes!("../tests/fixtures/story.hwpx");
    [
        (MenuCommand::EditHeader, HeaderFooterKind::Header, (3, 0), (7, 0), "header.hwp", hwp),
        (MenuCommand::EditFooter, HeaderFooterKind::Footer, (2, 0), (6, 0), "footer.hwp", hwp),
        (MenuCommand::EditHeader, HeaderFooterKind::Header, (3, 0), (7, 0), "header.hwpx", hwpx),
        (MenuCommand::EditFooter, HeaderFooterKind::Footer, (2, 0), (6, 0), "footer.hwpx", hwpx),
        (MenuCommand::EditHeader, HeaderFooterKind::Header, (1, 1), (3, 3), "header-caret.hwp", hwp),
        (MenuCommand::EditFooter, HeaderFooterKind::Footer, (2, 2), (6, 6), "footer-caret.hwpx", hwpx),
    ]
}

fn story_selection_fixture(name: &str, original: &[u8]) -> Vec<u8> {
    use jueony_editor_native::{DocumentFormat, HeaderFooterPages, ReplaceHeaderFooterText, ReplaceText, TextRange};
    if !name.starts_with("header.") {
        return original.to_vec();
    }
    let mut editor = jueony_editor_native::open();
    let first = jueony_editor_native::Paragraph { section: 0, index: 0 };
    let version = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "인접 본문유지 본문",
    }).unwrap();
    let mut version = editor.split_paragraph(body, TextPosition { paragraph: first, byte: "인접 본문".len() }).unwrap().version;
    for (kind, pages, replacement) in [
        (HeaderFooterKind::Header, HeaderFooterPages::All, "가😀다"),
        (HeaderFooterKind::Footer, HeaderFooterPages::Odd, "꼬리 그대로"),
    ] {
        let story = editor.create_header_footer(version, 0, kind, pages).unwrap();
        version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: story.version, address: story.address, bytes: 0..0, replacement,
        }).unwrap();
    }
    let format = if name.ends_with(".hwpx") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
    editor.encode_document(version, format).unwrap()
}

#[test]
fn story_selection_restarts_with_original_owner_and_preserves_cancelled_changes() {
    on_worker_desktop("story_selection_restarts_with_original_owner_and_preserves_cancelled_changes", || {
        use super::window_footnote_test::exercise_story_modal_selection;
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "머리말·꼬리말 선택 검사" }).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        for (menu, kind, range, bytes_range, name, bytes) in story_selection_cases() {
            let path = scratch.path().join(name);
            let bytes = story_selection_fixture(name, bytes);
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(window.hwnd, path.clone());
            let (version, address, _) = state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap();
            assert_eq!(exercise_story_modal_selection(&window, menu, Some(range), true), range);
            let saved = state.restored_story_selection(address).unwrap();
            assert_eq!((saved.anchor, saved.focus), bytes_range);
            assert_eq!(exercise_story_modal_selection(&window, menu, Some((0, 0)), false), (0, 0));
            assert_eq!(state.restored_story_selection(address), Some(saved));
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);

        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", STORY_RESTART_PROBE, "--nocapture"])
            .env(STORY_RESTART_ROOT, scratch.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
    });
}

#[test]
fn story_selection_restart_probe() {
    if std::env::var_os(STORY_RESTART_ROOT).is_none() { return; }
    on_worker_desktop(STORY_RESTART_PROBE, || {
        use super::window_footnote_test::exercise_story_modal_selection;
        use jueony_editor_native::{DocumentFormat, ReplaceHeaderFooterText, ReplaceText, TextRange};
        let root = PathBuf::from(std::env::var_os(STORY_RESTART_ROOT).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        let mut editor = jueony_editor_native::open();
        for (menu, kind, range, _, name, _) in story_selection_cases() {
            let path = root.join(name);
            let bytes = std::fs::read(&path).unwrap();
            state.open_document_path(window.hwnd, path.clone());
            assert_eq!(exercise_story_modal_selection(&window, menu, None, false), range);
            let (_, owner, original) = state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap();
            let opposite = match kind { HeaderFooterKind::Header => HeaderFooterKind::Footer, HeaderFooterKind::Footer => HeaderFooterKind::Header };
            let (_, other, _) = state.preview.borrow().header_footer_for_edit(opposite).unwrap().unwrap();
            assert!(state.restored_story_selection(other).is_none());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            let version = editor.open_document(&bytes).unwrap();
            let address = editor.page_header_footer(version, 0, kind).unwrap().unwrap();
            let changed = if name.starts_with("header.") {
                let paragraph = jueony_editor_native::Paragraph { section: 0, index: 1 };
                let before = editor.paragraph(version, paragraph).unwrap().to_owned();
                let changed = editor.replace_text(ReplaceText {
                    version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "새🧪",
                }).unwrap();
                assert_eq!(editor.paragraph(changed, paragraph).unwrap(), format!("새🧪{before}"));
                changed
            } else {
                editor.replace_header_footer_text(ReplaceHeaderFooterText {
                    version, address, bytes: 0..0, replacement: "새",
                }).unwrap()
            };
            let format = if name.ends_with(".hwpx") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            let changed = editor.encode_document(changed, format).unwrap();
            std::fs::write(&path, &changed).unwrap();
            assert!(state.restored_story_selection(owner).is_none());
            state.open_document_path(window.hwnd, path.clone());
            let (_, reopened_owner, reopened_text) = state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap();
            if name.starts_with("header.") {
                assert_eq!((reopened_owner, reopened_text), (owner, original));
            }
            assert!(state.restored_story_selection(reopened_owner).is_none());
            assert_eq!(exercise_story_modal_selection(&window, menu, None, false), (0, 0));
            assert_eq!(std::fs::read(path).unwrap(), changed);
        }
    });
}

#[test]
#[ignore = "requires the two-warning HWP/HWPX pair in JUEONY_AUDIT_FIXTURES"]
fn audit_menu_selects_second_actual_warning_in_both_formats() {
    on_test_desktop("AuditMenu", |_| {
        use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GetDlgItem, GetWindow,
            IDOK, KillTimer, LB_GETCOUNT, LB_SETCURSEL, SetTimer};
        unsafe extern "system" fn select(owner: HWND, _: u32, _: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Ok(list) = (unsafe { GetDlgItem(Some(dialog), 440) }) else { return };
            let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
            if count >= 2 {
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(1)), None); }
            }
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
        }

        let directory = PathBuf::from(std::env::var_os("JUEONY_AUDIT_FIXTURES").unwrap());
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        for ext in ["hwp", "hwpx"] {
            let path = directory.join(format!("merged-overflow-{ext}.{ext}"));
            let before = std::fs::read(&path).unwrap();
            state.open_document_path(hwnd, path.clone());
            let (checked, report) = state.preview.borrow().current_cell_audit().unwrap();
            assert_eq!(report.issues.len(), 2, "{ext}");
            assert_ne!(report.issues[0].cell.model_cell, report.issues[1].cell.model_cell);
            assert!(state.preview.borrow_mut().follow_cell_audit(&checked, &report.issues[1]));
            let expected = state.preview.borrow().cell_view_overlay().0.unwrap();
            assert!(state.preview.borrow_mut().follow_cell_audit(&checked, &report.issues[0]));
            assert_ne!(state.preview.borrow().cell_view_overlay().0, Some(expected));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 10, Some(select)) }, 0);
            command(hwnd, MenuCommand::AuditCells);
            let _ = unsafe { KillTimer(Some(hwnd), 127) };
            assert_eq!(state.preview.borrow().cell_view_overlay().0, Some(expected), "{ext}");
            assert_eq!(std::fs::read(path).unwrap(), before);
            command(hwnd, MenuCommand::New);
            assert!(!state.preview.borrow_mut().follow_cell_audit(&checked, &report.issues[1]));
        }
    });
}

#[test]
fn native_inline_picture_highlight_restores_only_exact_saved_files() {
    on_test_desktop("PictureRestore", |_| {
        use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, TextPosition};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "그림 업무" }).unwrap();
        let first = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let second = workspaces.state().active_workspace().unwrap();
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[30, 120, 200, 255]).unwrap();
        writer.finish().unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let original = editor.insert_inline_png(blank, at, PageLength(2400), PageLength(1200), &png).unwrap();
        let other_blank = editor.create_document().unwrap();
        let shifted = editor.paste_body(other_blank, at, at, "앞 문단\n").unwrap().version;
        let moved = editor.insert_inline_png(shifted, TextPosition { paragraph: Paragraph { index: 1, ..at.paragraph }, byte: 0 },
            PageLength(4800), PageLength(1200), &png).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
            let path = scratch.path().join(format!("picture.{ext}"));
            let bytes = editor.encode_document(original, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let open = || {
                let window = Window::create().unwrap();
                window.state.enable_document_tabs(window.hwnd).unwrap();
                window.state.load_view_profile(profile.clone());
                window.state.open_document_path(window.hwnd, path.clone());
                window
            };
            let window = open();
            let bounds = window.state.preview.borrow().page().unwrap().pictures[0].bounds;
            assert!(window.state.preview.borrow_mut().begin_text_drag(
                bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0,
            ).is_some());
            // Only a picture selection whose frame was painted is saved (N015 receipt). A click in
            // the window paints it at once (window_pointer_drag.rs); this selection is made in the
            // preview, so the hidden window is shown and drawn before the view is saved.
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            assert!(!window.state.preview.borrow().has_unpainted_inline_picture_selection(), "{format:?}: painted selection");
            window.state.persist_document_view();
            drop(window);
            let reopened = open();
            assert_eq!(reopened.state.preview.borrow().picture_selection_bounds(), Some(bounds));
            drop(reopened);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
            assert!(open().state.preview.borrow().picture_selection_bounds().is_none());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
            let changed = editor.encode_document(moved, format).unwrap();
            std::fs::write(&path, &changed).unwrap();
            let reopened = open();
            assert!(reopened.state.preview.borrow().picture_selection_bounds().is_none());
            assert_eq!(std::fs::read(&path).unwrap(), changed);
        }
    });
}
use super::TEST_WINDOW_CLASS as TEST_WINDOWS;

#[test]
fn native_document_tabs_isolate_document_state() {
    on_test_desktop("Tabs", exercise_tabs);
}

#[test]
fn native_directed_body_drag_delete_roundtrips_both_formats() {
    on_test_desktop("BodySpanDelete", |_| {
        use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };
        let blank = editor.create_document().unwrap();
        let original_paragraphs = ["앞🙂", "중간 한글", "끝뒤"];
        let original = editor.paste_body(blank, at(0, 0), at(0, 0), &original_paragraphs.join("\n")).unwrap().version;
        for (name, format, reverse) in [
            ("forward.hwp", DocumentFormat::Hwp, false),
            ("reverse.hwp", DocumentFormat::Hwp, true),
            ("forward.hwpx", DocumentFormat::Hwpx, false),
            ("reverse.hwpx", DocumentFormat::Hwpx, true),
        ] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(original, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let point = |at| {
                let rect = editor.caret_rect(reopened, at).unwrap();
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let view = state.view.get().page(width, height, state.preview.borrow().sheet());
                let scale = f64::from(dpi(hwnd)) / 96.0;
                let x = ((f64::from(view.left) + rect.x * f64::from(view.zoom)) * scale).round() as u16
                    + state.document_client_left(hwnd) as u16;
                let y = ((f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * scale)
                    .round() as u16 + state.tab_height.get() as u16;
                LPARAM(((y as isize) << 16) | x as isize)
            };
            let start = at(0, "앞".len());
            let end = at(2, "끝".len());
            let (anchor, focus) = if reverse { (end, start) } else { (start, end) };
            let version = || state.preview.borrow().paragraph_snapshot().unwrap().version;
            let initial = version();
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point(anchor)));
                SendMessageW(hwnd, WM_MOUSEMOVE, Some(WPARAM(1)), Some(point(focus)));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point(focus)));
            }
            {
                let preview = state.preview.borrow();
                assert!(preview.has_body_span(), "{name}");
                let snapshot = preview.paragraph_snapshot().unwrap();
                assert_eq!((snapshot.paragraph, snapshot.caret), (focus.paragraph, focus.byte), "{name}");
                assert_eq!(snapshot.version, initial, "{name}");
                let units: u32 = preview.body_span_fragments().iter().map(|fragment| fragment.utf16.len() as u32).sum();
                assert_eq!(units as usize, "🙂중간 한글끝".encode_utf16().count(), "{name}");
            }
            state.paint(hwnd);
            assert_eq!(state.paint_error.get(), None, "{name}");
            let highlights = state.renderer.borrow().search_highlight_count();
            assert!(highlights >= 3, "{name}: painted {highlights} highlight rectangles");
            shortcut(state, hwnd, VK_DELETE.0, false, false);
            let visible = || state.preview.borrow().page().unwrap().text.iter().map(|run| run.text.as_str()).collect::<String>();
            assert_eq!(visible(), "앞뒤", "{name}");
            assert!(!state.preview.borrow().has_body_span(), "{name}");
            assert_eq!(version().revision, initial.revision + 1, "{name}");
            shortcut(state, hwnd, VK_Z.0, true, false);
            assert_eq!(visible(), "앞🙂중간 한글끝뒤", "{name}");
            command(hwnd, MenuCommand::Save);
            let undone = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
            for (index, expected) in original_paragraphs.iter().enumerate() {
                assert_eq!(editor.paragraph(undone, at(index, 0).paragraph), Ok(*expected), "{name}");
            }
            shortcut(state, hwnd, VK_Z.0, true, true);
            assert_eq!(visible(), "앞뒤", "{name}");
            command(hwnd, MenuCommand::Save);
            let edited = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(editor.paragraph(edited, at(0, 0).paragraph), Ok("앞뒤"), "{name}");
            assert!(editor.paragraph(edited, at(1, 0).paragraph).is_err(), "{name}");
            println!("{name}: Win32 drag, UTF-16 highlights, single Delete/Undo/Redo, saved and reopened");
        }
    });
}

#[test]
fn native_section_default_tab_dialog_preserves_selection_and_neighbor() {
    on_test_desktop("SectionTabs", |_| {
        use jueony_editor_native::{DocumentFormat, PageLength};
        fn move_selection(hwnd: HWND) {
            let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) };
            state.preview.borrow_mut().move_horizontal(Direction::Left, false);
        }

        let window = Window::create().unwrap();
        let state = &window.state;
        state.enable_document_tabs(window.hwnd).unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let fixture = editor.open_document(include_bytes!("../tests/fixtures/section-default-tabs.hwpx")).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("section-tabs.{extension}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let source = editor.open_document(&bytes).unwrap();
            let neighbor = editor.page_layout(source, 1..2).unwrap();
            let original = editor.section_default_tab_spacing(source, 0).unwrap();
            state.open_document_path(window.hwnd, input.clone());
            let before = state.preview.borrow().current_section_tabs().unwrap();
            let text = state.preview.borrow().paragraph_snapshot().unwrap().text.to_owned();
            shortcut(state, window.hwnd, VK_RIGHT.0, false, false);
            drive_single_line_dialog(&window, MenuCommand::SectionDefaultTabs, "구역 기본 탭 간격",
                Some("6400"), Some(move_selection));
            assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
            assert_eq!(state.preview.borrow().current_section_tabs().unwrap(), before);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, text);
            command(window.hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().current_section_tabs().unwrap(), before);
            shortcut(state, window.hwnd, VK_RIGHT.0, false, false);
            shortcut(state, window.hwnd, VK_RIGHT.0, false, false);
            shortcut(state, window.hwnd, VK_LEFT.0, false, true);
            let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
            assert_ne!(selection.start, selection.end);
            let before = state.preview.borrow().current_section_tabs().unwrap();
            let x = state.preview.borrow().active_caret_at("가\t".len()).unwrap().x;
            submit_tab_dialog(&window, MenuCommand::SectionDefaultTabs, "구역 기본 탭 간격", "6500");
            let after = state.preview.borrow().current_section_tabs().unwrap();
            assert_eq!(after.2, PageLength(6500));
            assert_eq!(after.0.revision, before.0.revision + 1);
            assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
            assert!(state.preview.borrow().active_caret_at("가\t".len()).unwrap().x > x + 20.0);
            command(window.hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, original);
            command(window.hwnd, MenuCommand::Redo);
            let output = scratch.path().join(format!("section-edited.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.section_default_tab_spacing(reopened, 0), Ok(PageLength(6500)));
            assert_eq!(editor.page_layout(reopened, 1..2).unwrap(), neighbor);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    });
}

#[test]
fn native_paragraph_tab_dialog_preserves_caret_and_neighbor_in_both_formats() {
    on_test_desktop("ParagraphTabs", |_| {
        use jueony_editor_native::{DocumentFormat, Paragraph, ParagraphTabStop, TextPosition};

        let window = Window::create().unwrap();
        let state = &window.state;
        state.enable_document_tabs(window.hwnd).unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..paragraph };
        let at = TextPosition { paragraph, byte: 0 };
        let blank = editor.create_document().unwrap();
        let fixture = editor.paste_body(blank, at, at, "앞🙂뒤\n이웃 문단").unwrap().version;
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("paragraph-tabs.{extension}"));
            let original = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            let source = editor.open_document(&original).unwrap();
            let adjacent_tabs = editor.paragraph_tabs(source, neighbor).unwrap();
            state.open_document_path(window.hwnd, input.clone());
            shortcut(state, window.hwnd, VK_RIGHT.0, false, false);
            shortcut(state, window.hwnd, VK_RIGHT.0, false, false);
            shortcut(state, window.hwnd, VK_LEFT.0, false, true);
            let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
            assert_ne!(selection.start, selection.end);
            let snapshot = state.preview.borrow().current_paragraph_tabs().unwrap();
            let caret = state.preview.borrow().active_caret_at("앞".len()).unwrap();
            answer_single_line_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치", None);
            assert_eq!(state.preview.borrow().current_paragraph_tabs().unwrap(), snapshot);
            assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
            submit_tab_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치",
                "자동왼쪽:0; 자동오른쪽:1; 14400:오른쪽:1; 7200:왼쪽:0");
            assert_eq!(state.preview.borrow().current_paragraph_tabs().unwrap(), snapshot);
            submit_tab_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치",
                "자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0; 14400:오른쪽:1");
            let updated = state.preview.borrow().current_paragraph_tabs().unwrap();
            assert_eq!(updated.0.revision, snapshot.0.revision + 1);
            assert_eq!(updated.2.stops, [
                ParagraphTabStop { position: 7200, alignment: 0, leader: 0 },
                ParagraphTabStop { position: 14400, alignment: 1, leader: 1 },
            ]);
            assert!(updated.2.auto_right);
            assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
            assert_eq!(state.preview.borrow().active_caret_at("앞".len()).unwrap(), caret);
            command(window.hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().current_paragraph_tabs().unwrap().2, snapshot.2);
            command(window.hwnd, MenuCommand::Redo);
            let output = scratch.path().join(format!("paragraph-edited.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph_tabs(reopened, paragraph), Ok(updated.2));
            assert_eq!(editor.paragraph_tabs(reopened, neighbor), Ok(adjacent_tabs));
            assert_eq!(editor.paragraph(reopened, neighbor), Ok("이웃 문단"));
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    });
}

#[test]
fn native_formatting_dialogs_reject_stale_targets_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, workspaces::WorkspaceCommand};
    use super::window_body_font::tests::{operate_popup, operate_popup_with};

    fn state(hwnd: HWND) -> &'static WindowState {
        unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) }
    }

    fn move_caret(hwnd: HWND) {
        state(hwnd).preview.borrow_mut().move_horizontal(Direction::Right, false);
    }

    fn rename_workspace(hwnd: HWND) {
        let directory = state(hwnd).view_profile.borrow().as_ref().unwrap()
            .with_area(ProfileArea::Workspaces).existing().unwrap().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: "새 업무 이름" }).unwrap();
    }

    fn edit_document(hwnd: HWND) {
        assert!(state(hwnd).preview.borrow_mut().insert_character('X'));
    }

    fn replace_file(hwnd: HWND) {
        let state = state(hwnd);
        let path = state.preview.borrow().file_path().unwrap().to_path_buf();
        let source = path.with_file_name(format!("source.{}", path.extension().unwrap().to_str().unwrap()));
        state.open_document_path(hwnd, source);
    }

    fn open_other_tab(hwnd: HWND) {
        let state = state(hwnd);
        let path = state.preview.borrow().file_path().unwrap().to_path_buf();
        let copy = path.with_file_name(format!("other.{}", path.extension().unwrap().to_str().unwrap()));
        assert!(state.create_document_tab(hwnd, Some(copy)));
    }

    on_test_desktop("StaleFormatting", |_| {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let window_state = &window.state;
            window_state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            WorkspaceStore::open(&directory).unwrap().apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            window_state.load_view_profile(profile.clone());
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph, byte };
            let blank = editor.create_document().unwrap();
            let fixture = editor.paste_body(blank, at(0), at(0), "앞한📝끝\n이웃").unwrap().version;
            let bytes = editor.encode_document(fixture, format).unwrap();
            let input = scratch.path().join(format!("source.{extension}"));
            let other = scratch.path().join(format!("other.{extension}"));
            std::fs::write(&input, &bytes).unwrap();
            std::fs::write(&other, &bytes).unwrap();
            window_state.open_document_path(hwnd, input.clone());
            let version = || window_state.preview.borrow().paragraph_snapshot().unwrap().version;
            let tabs = || window_state.preview.borrow().current_paragraph_tabs().unwrap().2;
            let before = version();
            let original_tabs = tabs();
            let stale = || assert_eq!(window_state.preview.borrow().notice(),
                Some("서식을 열었을 때의 대상이 변경되었습니다."));
            let select = || {
                for _ in 0..4 {
                    shortcut(window_state, hwnd, VK_LEFT.0, false, false);
                }
                shortcut(window_state, hwnd, VK_RIGHT.0, false, false);
                shortcut(window_state, hwnd, VK_RIGHT.0, false, true);
                shortcut(window_state, hwnd, VK_RIGHT.0, false, true);
            };
            let input_tabs = "자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0";
            select();
            operate_popup_with(hwnd, MenuCommand::FontLatin, Some(b'1'), Some(move_caret));
            stale();
            assert_eq!(version(), before);
            select();
            drive_single_line_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치",
                Some(input_tabs), Some(move_caret));
            stale();
            assert_eq!(version(), before);
            assert_eq!(tabs(), original_tabs);
            select();
            operate_popup_with(hwnd, MenuCommand::FontLatin, Some(b'1'), Some(rename_workspace));
            stale();
            assert_eq!(version(), before);
            assert!(profile.existing().unwrap().is_none_or(|dir| !dir.join("recent-fonts.json").exists()));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);

            select();
            let selection = || window_state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            operate_popup(hwnd, MenuCommand::FontLatin, None);
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);
            operate_popup(hwnd, MenuCommand::FontLatin, Some(b'1'));
            assert_eq!(version().revision, before.revision + 1);
            assert_eq!(selection(), selected);
            let font_copy = scratch.path().join(format!("font-edited.{extension}"));
            window_state.preview.borrow_mut().save_new_file(font_copy.clone()).unwrap();
            let reopened = editor.open_file(font_copy).unwrap();
            let source = editor.open_document(&bytes).unwrap();
            let mut expected = editor.body_font_ids_at(source, at(3)).unwrap();
            expected[1] = editor.font_declarations(source, 1).unwrap()[0].0;
            assert_ne!(editor.body_font_ids_at(source, at(3)), Ok(expected));
            for byte in [3, 6] {
                assert_eq!(editor.body_font_ids_at(reopened, at(byte)), Ok(expected));
            }
            assert_eq!(editor.body_font_ids_at(reopened, at(10)), editor.body_font_ids_at(source, at(10)));
            assert_eq!(editor.paragraph(reopened, Paragraph { index: 1, ..paragraph }), Ok("이웃"));
            command(hwnd, MenuCommand::Undo);
            let undo_copy = scratch.path().join(format!("font-undone.{extension}"));
            window_state.preview.borrow_mut().save_new_file(undo_copy.clone()).unwrap();
            let undone = editor.open_file(undo_copy).unwrap();
            assert_eq!(editor.body_font_ids_at(undone, at(3)), editor.body_font_ids_at(source, at(3)));

            select();
            let revision = version().revision;
            drive_single_line_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치",
                Some(input_tabs), Some(edit_document));
            stale();
            assert_eq!(version().revision, revision + 1);
            assert_eq!(tabs(), original_tabs);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(window_state.preview.borrow().paragraph_snapshot().unwrap().text, "앞한📝끝");

            let old_tab = window_state.active_document_tab();
            select();
            operate_popup_with(hwnd, MenuCommand::FontLatin, Some(b'1'), Some(replace_file));
            stale();
            assert_eq!(window_state.active_document_tab(), old_tab);
            assert_eq!(window_state.preview.borrow().file_path(), Some(input.as_path()));
            let reopened_version = version();
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), reopened_version);

            drive_single_line_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치",
                Some(input_tabs), Some(open_other_tab));
            stale();
            assert_ne!(window_state.active_document_tab(), old_tab);
            assert_eq!(window_state.preview.borrow().file_path(), Some(other.as_path()));
            assert_eq!(tabs(), original_tabs);
            let reopened_version = version();
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), reopened_version);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            assert_eq!(std::fs::read(other).unwrap(), bytes);
        }
    });
}

fn submit_tab_dialog(window: &Window, menu: MenuCommand, title: &'static str, input: &'static str) {
    answer_single_line_dialog(window, menu, title, Some(input));
}

pub(super) fn answer_single_line_dialog(
    window: &Window, menu: MenuCommand, title: &'static str, input: Option<&'static str>,
) {
    drive_single_line_dialog(window, menu, title, input, None);
}

pub(super) fn drive_single_line_dialog(
    window: &Window, menu: MenuCommand, title: &'static str, input: Option<&str>,
    before_submit: Option<fn(HWND)>,
) {
    drive_single_line_dialogs(window, menu, &[(title, input, before_submit)]);
}

pub(super) fn drive_single_line_dialog_with(
    window: &Window, title: &'static str, input: Option<&str>, before_submit: Option<fn(HWND)>,
    trigger: impl FnOnce(),
) {
    drive_single_line_dialog_steps_with(window, &[(title, input, before_submit)], trigger);
}

type DialogStep<'a> = (&'static str, Option<&'a str>, Option<fn(HWND)>);

fn drive_single_line_dialogs(window: &Window, menu: MenuCommand, steps: &[DialogStep<'_>]) {
    drive_single_line_dialog_steps_with(window, steps, || command(window.hwnd, menu));
}

fn drive_single_line_dialog_steps_with(window: &Window, steps: &[DialogStep<'_>], trigger: impl FnOnce()) {
    use std::collections::VecDeque;
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, IDOK, SetDlgItemTextW};

    type DialogAnswer = (&'static str, Option<String>, Option<fn(HWND)>);
    thread_local! { static SAMPLE: RefCell<VecDeque<DialogAnswer>> = const { RefCell::new(VecDeque::new()) }; }
    unsafe extern "system" fn submit(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((title, sample, before_submit)) = SAMPLE.with_borrow_mut(VecDeque::pop_front) else { return };
        let caption: Vec<_> = title.encode_utf16().chain([0]).collect();
        let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(caption.as_ptr())) }) else {
            SAMPLE.with_borrow_mut(|steps| steps.push_front((title, sample, before_submit)));
            return;
        };
        unsafe {
            if SAMPLE.with_borrow(VecDeque::is_empty) {
                let _ = KillTimer(Some(owner), timer);
            }
            let Some(sample) = sample else {
                SendMessageW(dialog, WM_CLOSE, None, None);
                return;
            };
            let encoded: Vec<_> = sample.encode_utf16().chain([0]).collect();
            if GetDlgItem(Some(dialog), 610).is_ok()
                && SetDlgItemTextW(dialog, 610, PCWSTR(encoded.as_ptr())).is_ok()
            {
                if let Some(before_submit) = before_submit {
                    before_submit(owner);
                }
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
            } else {
                SAMPLE.with_borrow_mut(|steps| steps.push_front((title, Some(sample), before_submit)));
                SendMessageW(dialog, WM_CLOSE, None, None);
            }
        }
    }
    SAMPLE.with_borrow_mut(|pending| pending.extend(steps.iter().map(|&(title, text, before)| (title, text.map(str::to_owned), before))));
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), 125, 10, Some(submit)) }, 0);
    trigger();
    let _ = unsafe { KillTimer(Some(window.hwnd), 125) };
    assert!(SAMPLE.take().is_empty(), "native text dialog did not receive an answer");
}

/// G003 (NR-02): the minimum Windows runner's focus case, addressable by its checklist ID.
#[test]
fn g003_real_window_focus_click_keys_and_f5_restore_in_both_formats() {
    native_nested_caret_and_f5_block_restore_in_both_formats();
}

#[test]
fn native_nested_caret_and_f5_block_restore_in_both_formats() {
    on_test_desktop("NestedCell", |_| {
        use jueony_editor_native::view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use jueony_editor_native::{DocumentFormat, Paragraph};

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "중첩 셀" }).unwrap();
        state.load_view_profile(profile);

        let mut editor = jueony_editor_native::open();
        let input = include_bytes!("../tests/fixtures/nested-cell-state.hwpx");
        let source = editor.open_document(input).unwrap();
        let hwp = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
        for (ext, bytes) in [("hwp", hwp.as_slice()), ("hwpx", input.as_slice())] {
            let path = scratch.path().join(format!("nested.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let version = editor.open_document(bytes).unwrap();
            let root = (0..8).find_map(|index| editor.tables(version, Paragraph { section: 0, index }).ok()?.into_iter().next()).unwrap();
            let table = CellTablePath::new(root, &[
                NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
                NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
            ]).unwrap();
            let resolver = editor.cell_view_resolver(version).unwrap();
            let anchor = CellCoordinate { row: 0, column: 0 };
            let (page, bounds) = resolver.block(&table, anchor, anchor).expect("nested layout");
            assert_eq!(page, state.preview.borrow().page().unwrap().index);
            let caret = resolver.caret(&table, CellViewLocation::Caret {
                cell: anchor, paragraph: 0, byte: "중".len() as u32,
            }).expect("nested UTF-8 boundary");
            let end = resolver.caret(&table, CellViewLocation::Caret {
                cell: anchor, paragraph: 0, byte: "중첩 셀🙂".len() as u32,
            }).unwrap_or_else(|| panic!("{ext}: caret after the final emoji"));
            assert!(end.y > caret.y || (end.y == caret.y && end.x > caret.x));
            assert!(caret.x >= bounds[0].x);
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let view = state.view.get().page(width, height, state.preview.borrow().sheet());
            let scale = f64::from(dpi(hwnd)) / 96.0;
            let click_x = (caret.x - 2.0).min(bounds[0].x + bounds[0].width - 2.0);
            let x = ((f64::from(view.left) + click_x * f64::from(view.zoom)) * scale).round() as u16
                + state.document_client_left(hwnd) as u16;
            let y = ((f64::from(view.top) + (caret.y + caret.height / 2.0) * f64::from(view.zoom)) * scale).round() as u16
                + state.tab_height.get() as u16;
            let point = LPARAM(((y as isize) << 16) | x as isize);
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
            }
            let selected = state.preview.borrow().cell_view_overlay().0.expect("Win32 nested caret");
            command(hwnd, MenuCommand::New);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().cell_view_overlay().0, Some(selected));
            for _ in "중첩 셀🙂".chars() {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            assert_eq!(state.preview.borrow().cell_view_overlay().0, Some(end));
            let _ = unsafe { SetFocus(Some(hwnd)) };
            assert_eq!(unsafe { GetFocus() }, hwnd);
            window.draw_initial_frame().unwrap();
            command(hwnd, MenuCommand::New);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().cell_view_overlay().0, Some(end));
            shortcut(state, hwnd, VK_F5.0, false, false);
            assert_eq!(state.preview.borrow().cell_view_overlay().1, bounds);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            let block = state.preview.borrow().cell_view_overlay().1.to_vec();
            assert_eq!(block.len(), 2);
            window.draw_initial_frame().unwrap();
            command(hwnd, MenuCommand::New);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().cell_view_overlay().1, block);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn native_document_view_restores_only_for_the_bound_file_and_workspace() {
    on_test_desktop("DocumentView", exercise_document_view);
}

#[test]
fn native_page_break_updates_caret_and_round_trips_both_formats() {
    on_test_desktop("PageBreak", |desktop| {
        use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let body = Paragraph { section: 0, index: 0 };
        let version = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "앞📝뒤",
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("before.{ext}"));
            std::fs::write(&input, editor.encode_document(version, format).unwrap()).unwrap();
            state.open_document_path(hwnd, input.clone());
            shortcut(state, hwnd, VK_RIGHT.0, false, true);
            assert!(edit_menu_enabled(hwnd, MenuCommand::InsertPageBreak));
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert!(edit_menu_enabled(hwnd, MenuCommand::InsertPageBreak));
            use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
            let press_break = || {
                let mut saved = [0; 256];
                unsafe { GetKeyboardState(&mut saved).unwrap() };
                let mut keys = saved;
                keys[VK_CONTROL.0 as usize] = 0x80;
                unsafe { SetKeyboardState(&keys).unwrap() };
                window.dispatch_message(&MSG {
                    hwnd, message: WM_KEYDOWN, wParam: WPARAM(VK_RETURN.0.into()),
                    lParam: LPARAM(1), ..MSG::default()
                });
                unsafe { SetKeyboardState(&saved).unwrap() };
            };
            let before = state.preview.borrow().text_snapshot().unwrap().version;
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            press_break();
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);
            service.end().unwrap();
            state.tsf_update(hwnd);
            press_break();
            let page_and_caret = || {
                let preview = state.preview.borrow();
                (preview.page().unwrap().index, preview.text_snapshot().unwrap().caret)
            };
            assert_eq!(page_and_caret(), (1, 0));
            window.draw_initial_frame().unwrap();
            {
                let tsf = state.tsf.borrow();
                let tsf = tsf.as_ref().unwrap();
                assert_eq!(String::from_utf16(&tsf.staging_view().0).unwrap(), "📝뒤");
                assert!(tsf.geometry_snapshot().1.iter().any(|caret| caret.position == 0 && !caret.clipped));
            }
            command(hwnd, MenuCommand::Undo);
            assert_scope(&window, desktop, &input, "앞📝뒤", 0);
            assert_eq!(page_and_caret().0, 0);
            command(hwnd, MenuCommand::Redo);
            if page_and_caret().0 == 0 {
                state.navigate_document_page(hwnd, PageDirection::Next);
            }
            assert_eq!(page_and_caret().0, 1);

            let output = scratch.path().join(format!("after.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let before = editor.open_file(input).unwrap();
            let after = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(before, 0..1).unwrap().total_pages, 1);
            assert_eq!(editor.page_layout(after, 0..2).unwrap().total_pages, 2);
            assert_eq!(editor.paragraph(after, Paragraph { index: 1, ..body }).unwrap(), "📝뒤");
        }
    });
}

#[test]
fn b120_selected_text_moves_intact_to_next_page_in_current_tab() {
    on_test_desktop("B120SelectedPageBoundary", |_| {
        use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut editor = jueony_editor_native::open();
        let body = Paragraph { section: 0, index: 0 };
        let original = "앞📝뒤";
        let blank = editor.create_document().unwrap();
        let source = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: original,
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("selected.{ext}"));
            let bytes = editor.encode_document(source, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            state.load_view_profile(profile.clone());
            state.enable_document_tabs(hwnd).unwrap();
            let parked = state.active_document_tab().unwrap();
            let untouched = state.preview.borrow().document_version();
            assert!(state.create_document_tab(hwnd, Some(input.clone())));
            let active = state.active_document_tab();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetFocus(Some(hwnd)); }
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let before = {
                let preview = state.preview.borrow();
                let selected = preview.text_snapshot().unwrap();
                assert_eq!((selected.caret, selected.anchor), ("앞".len(), Some("앞📝".len())));
                selected.version
            };
            assert!(edit_menu_enabled(hwnd, MenuCommand::InsertPageBreak));
            command(hwnd, MenuCommand::InsertPageBreak);
            assert_eq!(state.active_document_tab(), active);
            assert_eq!(state.preview.borrow().document_version().revision, before.revision + 1);
            assert_eq!(state.preview.borrow().page().unwrap().index, 1);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, original);
            command(hwnd, MenuCommand::Redo);
            let output = scratch.path().join(format!("selected-result.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(saved, 0..2).unwrap().total_pages, 2);
            assert_eq!(editor.paragraph(saved, body), Ok("앞"));
            assert_eq!(editor.paragraph(saved, Paragraph { index: 1, ..body }), Ok("📝뒤"));
            assert_eq!(state.tabs.borrow().as_ref().unwrap().session.parked_preview(parked).unwrap().document_version(), untouched);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    });
}

#[test]
fn native_table_span_menus_edit_one_history_step_and_reopen_both_formats() {
    on_test_desktop("TableSpans", |_| {
        use jueony_editor_native::DocumentFormat;

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let fixture = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("table.{ext}"));
            let original = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(hwnd, input.clone());
            let structure = || {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                (page.table_cells.len(), page.merged_cells.len())
            };
            let revision = || state.preview.borrow().text_snapshot().unwrap().version.revision;
            assert_eq!(structure(), (4, 0));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::MarkMergeStart));
            click_table_cell(&window, 0, 1, false);
            assert!(edit_menu_enabled(hwnd, MenuCommand::MarkMergeStart));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::InsertPageBreak));
            let cell_revision = revision();
            shortcut(state, hwnd, windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN.0, true, false);
            assert_eq!(revision(), cell_revision);
            assert_eq!(structure(), (4, 0));
            assert_eq!(std::fs::read(&input).unwrap(), original);
            command(hwnd, MenuCommand::MarkMergeStart);
            assert!(!edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
            click_table_cell(&window, 0, 0, false);
            assert!(edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
            let before = revision();
            command(hwnd, MenuCommand::MergeTableCells);
            assert_eq!(revision(), before + 1);
            assert_eq!(structure(), (2, 1));
            assert!(edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(structure(), (4, 0));
            command(hwnd, MenuCommand::Redo);
            assert_eq!(structure(), (2, 1));

            let merged = scratch.path().join(format!("merged.{ext}"));
            state.preview.borrow_mut().save_new_file(merged.clone()).unwrap();
            state.open_document_path(hwnd, merged);
            assert_eq!(structure(), (2, 1));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
            click_table_cell(&window, 0, 0, true);
            assert!(edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
            let before = revision();
            command(hwnd, MenuCommand::SplitTableCell);
            assert_eq!(revision(), before + 1);
            assert_eq!(structure(), (4, 0));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(structure(), (2, 1));
            command(hwnd, MenuCommand::Redo);
            assert_eq!(structure(), (4, 0));
            let split = scratch.path().join(format!("split.{ext}"));
            state.preview.borrow_mut().save_new_file(split.clone()).unwrap();
            state.open_document_path(hwnd, split);
            assert_eq!(structure(), (4, 0));
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_hwpx_rectangle_merge_preserves_other_tables_and_rejects_stale_owners() {
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};

    on_test_desktop("RectangleTableOwners", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = |index| Paragraph { section: 0, index };
        let at = |index| TextPosition { paragraph: paragraph(index), byte: 0 };
        let blank = editor.create_document().unwrap();
        let body = editor.paste_body(blank, at(0), at(0), "\n사이\n").unwrap().version;
        let inserted = editor.insert_table_with_width(body, at(0), 3, 3, PageLength(27000)).unwrap();
        let table = inserted.table;
        let separator = (1..=3).find(|&index| editor.paragraph(inserted.version, paragraph(index)) == Ok("사이")).unwrap();
        let appended = editor.insert_table_with_width(inserted.version, at(separator + 1), 1, 2, PageLength(18000)).unwrap();
        let sibling = appended.table;
        let addr = |table, row, column, paragraph| CellParagraph { table, row, column, paragraph };
        let entries = [(0, 0, "AA"), (0, 1, "AB"), (0, 2, "AC"), (1, 0, "BA"), (1, 1, "BB"),
            (1, 2, "BC"), (2, 0, "CA"), (2, 1, "CB"), (2, 2, "CC")];
        let mut seed = appended.version;
        for (cell, value) in entries.map(|(row, col, text)| (addr(table, row, col, 0), text))
            .into_iter().chain([(addr(sibling, 0, 0, 0), "XY"), (addr(sibling, 0, 1, 0), "XZ")])
        {
            seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: value,
            }).unwrap().version;
        }
        for row in 0..3 {
            let cell = addr(table, row, 0, 0);
            let (width, _) = editor.table_cell_size(seed, cell).unwrap();
            seed = editor.set_table_cell_size(seed, cell, (width, PageLength(5000))).unwrap();
        }

        let source = scratch.path().join("two-tables.hwpx");
        let bytes = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        state.open_document_path(hwnd, source.clone());
        let activate = |owner, row, col, merged| {
            let point = table_cell_pointer_for(&window, Some(owner), row, col, merged);
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
            }
        };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let before = version();
        assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 11);
        activate(table, 0, 0, false);
        for key in [VK_F5, VK_RIGHT, VK_DOWN] {
            shortcut(state, hwnd, key.0, false, false);
        }
        assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 4);
        activate(table, 0, 0, false);
        command(hwnd, MenuCommand::MarkMergeStart);
        activate(sibling, 0, 1, false);
        assert!(!edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
        command(hwnd, MenuCommand::MergeTableCells);
        assert_eq!(version(), before);
        assert!(state.preview.borrow_mut().committed_unit(u16::from(b'Q')));
        command(hwnd, MenuCommand::Undo);
        activate(table, 1, 1, false);
        let stale = version();
        assert!(!edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
        command(hwnd, MenuCommand::MergeTableCells);
        assert_eq!(version(), stale);

        // Reload a clean history before the real rectangle edit.
        state.open_document_path(hwnd, source.clone());
        let regions = || state.preview.borrow().page().unwrap().table_cells.clone();
        let original = regions();
        activate(table, 1, 1, false);
        command(hwnd, MenuCommand::MarkMergeStart);
        activate(table, 0, 0, false);
        let before = version();
        assert!(edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
        command(hwnd, MenuCommand::MergeTableCells);
        assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
        let merged_bounds = state.preview.borrow().page().unwrap().merged_cells[0].bounds;
        let original_at = |row, column| original.iter().find(|entry| {
            entry.table == table && (entry.row, entry.column) == (row, column)
        }).unwrap().bounds;
        let top_left = original_at(0, 0);
        let bottom_right = original_at(1, 1);
        assert!((merged_bounds.height - (bottom_right.y + bottom_right.height - top_left.y)).abs() < 0.2);
        assert!((merged_bounds.width - (bottom_right.x + bottom_right.width - top_left.x)).abs() < 0.2);
        assert_eq!(regions(), original.iter().filter(|cell| cell.table != table || cell.row >= 2 || cell.column >= 2)
            .copied().collect::<Vec<_>>());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(regions(), original);
        let undone = version();
        command(hwnd, MenuCommand::Undo);
        assert_eq!(version(), undone);
        command(hwnd, MenuCommand::Redo);
        let output = scratch.path().join("merged.hwpx");
        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output.clone()).unwrap();
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        let merged_text: Vec<_> = layout.pages[0].text.iter().filter(|run| {
            let mid_x = run.bounds.x + run.bounds.width / 2.0;
            let mid_y = run.bounds.y + run.bounds.height / 2.0;
            (merged_bounds.x..merged_bounds.x + merged_bounds.width).contains(&mid_x)
                && (merged_bounds.y..merged_bounds.y + merged_bounds.height).contains(&mid_y)
        }).map(|run| run.text.as_str()).collect();
        assert_eq!(merged_text, ["AA", "AB", "BA", "BB"]);
        for (row, col, value) in entries.into_iter().filter(|(row, col, _)| *row >= 2 || *col >= 2) {
            assert_eq!(editor.cell_paragraph(reopened, addr(table, row, col, 0)), Ok(value));
        }
        assert_eq!(editor.cell_paragraph(reopened, addr(sibling, 0, 0, 0)), Ok("XY"));
        assert_eq!(editor.cell_paragraph(reopened, addr(sibling, 0, 1, 0)), Ok("XZ"));
        assert_eq!(editor.paragraph(reopened, paragraph(separator)), Ok("사이"));
        state.open_document_path(hwnd, output);
        let restored = state.preview.borrow().page().unwrap().merged_cells[0].bounds;
        assert_eq!(restored, merged_bounds);
        activate(table, 2, 0, false);
        command(hwnd, MenuCommand::MarkMergeStart);
        activate(table, 0, 2, false);
        assert!(!edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
        let before = version();
        command(hwnd, MenuCommand::MergeTableCells);
        assert_eq!(version(), before);
        activate(table, 0, 0, true);
        assert!(edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
        command(hwnd, MenuCommand::SplitTableCell);
        assert_eq!(version().revision, before.revision + 1);
        let split_regions = regions();
        assert_eq!(split_regions.len(), original.len());
        for (actual, prior) in split_regions.iter().zip(&original) {
            assert_eq!((actual.table, actual.row, actual.column), (prior.table, prior.row, prior.column));
            assert_eq!((actual.bounds.x, actual.bounds.width), (prior.bounds.x, prior.bounds.width));
            if actual.table == sibling {
                assert_eq!(actual.bounds, prior.bounds);
            }
        }
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().page().unwrap().merged_cells[0].bounds, restored);
        let undone = version();
        command(hwnd, MenuCommand::Undo);
        assert_eq!(version(), undone);
        command(hwnd, MenuCommand::Redo);
        assert_eq!(regions(), split_regions);
        let split = scratch.path().join("split.hwpx");
        state.preview.borrow_mut().save_new_file(split.clone()).unwrap();
        let reopened = editor.open_file(split.clone()).unwrap();
        assert_eq!(editor.cell_paragraph(reopened, addr(sibling, 0, 0, 0)), Ok("XY"));
        assert_eq!(editor.cell_paragraph(reopened, addr(sibling, 0, 1, 0)), Ok("XZ"));
        state.open_document_path(hwnd, split);
        assert_eq!(regions(), split_regions);
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    });
}

#[test]
fn native_table_fill_modals_cancel_and_apply_in_both_formats() {
    on_test_desktop("TableFill", |_| {
        use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText};

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (menu, title, seeds, expected) in [
                (MenuCommand::FillTableIntegers, "정수 채우기", ["007", "010"], "013"),
                (MenuCommand::FillTableDatesMonthly, "날짜 채우기", ["2024-01-31", ""], "2024-03-31"),
            ] {
                let mut editor = jueony_editor_native::open();
                let version = editor.create_document().unwrap();
                let anchor = Paragraph { section: 0, index: 0 };
                let mut version = editor.insert_table(version, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
                let table = editor.tables(version, anchor).unwrap()[0];
                for (row, column, replacement) in [(0, 0, seeds[0]), (0, 1, seeds[1]), (1, 2, "보존")] {
                    if !replacement.is_empty() {
                        let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                        version = editor.replace_cell_text(ReplaceCellText {
                            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                        }).unwrap().version;
                    }
                }
                let input = scratch.path().join(format!("{menu:?}-input.{ext}"));
                let output = scratch.path().join(format!("{menu:?}-output.{ext}"));
                let original = editor.encode_document(version, format).unwrap();
                std::fs::write(&input, &original).unwrap();
                state.open_document_path(hwnd, input.clone());
                assert!(!edit_menu_enabled(hwnd, menu));
                click_table_cell(&window, 0, 0, false);
                shortcut(state, hwnd, VK_F5.0, false, false);
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
                assert!(edit_menu_enabled(hwnd, menu));

                let revision = || state.preview.borrow().paragraph_snapshot().unwrap().version.revision;
                let has_text = |value| state.preview.borrow().page().unwrap().text.iter().any(|run| run.text == value);
                let before = revision();
                answer_fill_dialog(hwnd, menu, title, IDNO.0);
                assert_eq!(state.preview.borrow().notice(), Some("셀 채우기를 취소했습니다."));
                assert_eq!(revision(), before);
                assert!(!has_text(expected));
                answer_fill_dialog(hwnd, menu, title, IDYES.0);
                assert_eq!(revision(), before + 1);
                assert!(has_text(expected));
                command(hwnd, MenuCommand::Undo);
                assert!(!has_text(expected));
                command(hwnd, MenuCommand::Redo);
                assert!(has_text(expected));

                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let filled = std::fs::read(output).unwrap();
                let reopened = editor.open_document(&filled).unwrap();
                let table = editor.tables(reopened, anchor).unwrap()[0];
                for (row, value) in [(0, expected), (1, "보존")] {
                    let cell = CellParagraph { table, row, column: 2, paragraph: 0 };
                    assert_eq!(editor.cell_paragraph(reopened, cell).unwrap(), value);
                }
                let repeat = scratch.path().join(format!("{menu:?}-repeat.{ext}"));
                std::fs::write(&repeat, &filled).unwrap();
                state.open_document_path(hwnd, repeat.clone());
                click_table_cell(&window, 0, 0, false);
                for key in [VK_F5, VK_RIGHT, VK_RIGHT] {
                    shortcut(state, hwnd, key.0, false, false);
                }
                let before = revision();
                answer_fill_dialog(hwnd, menu, title, IDYES.0);
                assert_eq!(state.preview.borrow().notice(), Some("채울 값이 기존 셀 값과 같습니다."));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(revision(), before);
                assert!(has_text(expected));
                assert_eq!(std::fs::read(repeat).unwrap(), filled);
                assert_eq!(std::fs::read(input).unwrap(), original);
            }
        }
    });
}

#[test]
fn native_n010_fixed_value_fill_menu_cancels_applies_and_reopens_both_formats() {
    on_test_desktop("FixedValueFill", |_| {
        use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText};

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let menu = MenuCommand::FillTableCopies;
        let title = "같은 값 채우기";

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let version = editor.create_document().unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let mut version = editor.insert_table(version, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
            let table = editor.tables(version, anchor).unwrap()[0];
            for (row, column, replacement) in [(0, 0, "결재"), (1, 0, "보류"), (1, 2, "보존")] {
                let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let input = scratch.path().join(format!("copies-input.{ext}"));
            let output = scratch.path().join(format!("copies-output.{ext}"));
            let original = editor.encode_document(version, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(hwnd, input.clone());
            assert!(!edit_menu_enabled(hwnd, menu));
            // A one-row block copies the first cell to the rest of the row.
            click_table_cell(&window, 0, 0, false);
            shortcut(state, hwnd, VK_F5.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert!(edit_menu_enabled(hwnd, menu));

            let revision = || state.preview.borrow().paragraph_snapshot().unwrap().version.revision;
            let count = |value| state.preview.borrow().page().unwrap().text.iter().filter(|run| run.text == value).count();
            let before = revision();
            answer_fill_dialog(hwnd, menu, title, IDNO.0);
            assert_eq!(state.preview.borrow().notice(), Some("셀 채우기를 취소했습니다."));
            assert_eq!((revision(), count("결재")), (before, 1));
            answer_fill_dialog(hwnd, menu, title, IDYES.0);
            assert_eq!((revision(), count("결재")), (before + 1, 3), "{ext}");
            command(hwnd, MenuCommand::Undo);
            assert_eq!(count("결재"), 1);
            command(hwnd, MenuCommand::Redo);
            assert_eq!(count("결재"), 3);

            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let filled = std::fs::read(&output).unwrap();
            let reopened = editor.open_document(&filled).unwrap();
            let table = editor.tables(reopened, anchor).unwrap()[0];
            for (row, column, value) in [(0, 1, "결재"), (0, 2, "결재"), (1, 0, "보류"), (1, 1, ""), (1, 2, "보존")] {
                let cell = CellParagraph { table, row, column, paragraph: 0 };
                assert_eq!(editor.cell_paragraph(reopened, cell).unwrap(), value, "{ext} {row},{column}");
            }
            // Repeating the same fill changes nothing.
            click_table_cell(&window, 0, 0, false);
            for key in [VK_F5, VK_RIGHT, VK_RIGHT] {
                shortcut(state, hwnd, key.0, false, false);
            }
            let before = revision();
            answer_fill_dialog(hwnd, menu, title, IDYES.0);
            assert_eq!(state.preview.borrow().notice(), Some("채울 값이 기존 셀 값과 같습니다."));
            assert_eq!(revision(), before);
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    });
}

#[test]
fn native_n010_date_grid_menu_round_trips_both_formats() {
    exercise_native_n010_grid_fill::<true>("N010DateGrid");
}

#[test]
fn native_n010_integer_grid_menu_round_trips_both_formats() {
    exercise_native_n010_grid_fill::<false>("N010IntegerGrid");
}

fn exercise_native_n010_grid_fill<const DATES: bool>(desktop: &'static str) {
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_UP;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_ENABLEDPOPUP};

    thread_local! {
        static OBSERVED: Cell<bool> = const { Cell::new(false) };
        static REPLACE_SOURCE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }
    unsafe extern "system" fn approve(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        if let Some(path) = REPLACE_SOURCE.take() {
            let displaced = path.with_extension("displaced");
            std::fs::rename(&path, &displaced).unwrap();
            std::fs::copy(displaced, path).unwrap();
        }
        OBSERVED.set(true);
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), None);
        }
    }
    on_test_desktop(desktop, |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let anchor = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let inserted = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 }, 3, 4, PageLength(41_500)).unwrap();
        let mut version = inserted.version;
        let table = inserted.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let inputs: &[(u16, u16, &str)] = if DATES {
            &[(0, 0, "2024년 1월 31일 (수)"), (1, 0, "2023.01.30"), (2, 0, "2020-02-29"), (0, 3, "이웃")]
        } else {
            &[(0, 0, "001"), (0, 1, "003"), (1, 0, "-3"), (1, 1, "-5"), (2, 0, "07"), (2, 1, "07"), (0, 3, "이웃")]
        };
        let variants: &[(&str, MenuCommand, &[(u16, u16, &str)])] = if DATES {
            &[
                ("monthly", MenuCommand::FillTableDatesMonthly,
                    &[(0, 1, "2024년 2월 29일 (목)"), (0, 2, "2024년 3월 31일 (일)"),
                      (1, 1, "2023.02.28"), (1, 2, "2023.03.30"), (2, 1, "2020-03-29"), (2, 2, "2020-04-29")]),
                ("weekly", MenuCommand::FillTableDatesWeekly,
                    &[(0, 1, "2024년 2월 07일 (수)"), (0, 2, "2024년 2월 14일 (수)"),
                      (1, 1, "2023.02.06"), (1, 2, "2023.02.13"), (2, 1, "2020-03-07"), (2, 2, "2020-03-14")]),
            ]
        } else {
            &[("integer", MenuCommand::FillTableIntegers, &[(0, 2, "005"), (1, 2, "-7"), (2, 2, "07")])]
        };
        for &(row, column, value) in inputs {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement: value,
            }).unwrap().version;
        }
        let active = || state.preview.borrow().page_with_version().unwrap().0;
        let select = || {
            click_table_cell(&window, 2, 2, false);
            for key in [VK_F5, VK_LEFT, VK_LEFT, VK_UP, VK_UP] {
                shortcut(state, hwnd, key.0, false, false);
            }
        };
        let invoke = |fill| {
            OBSERVED.set(false);
            assert_ne!(unsafe { SetTimer(Some(hwnd), 251, 20, Some(approve)) }, 0);
            command(hwnd, fill);
            let _ = unsafe { KillTimer(Some(hwnd), 251) };
            OBSERVED.get()
        };
        for ((variant, fill, expected), (format, ext)) in variants.iter().copied().flat_map(|variant| {
            [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")].into_iter().map(move |format| (variant, format))
        }) {
            let source = scratch.path().join(format!("original-{variant}.{ext}"));
            let input = editor.encode_document(version, format).unwrap();
            std::fs::write(&source, &input).unwrap();
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            select();
            let before = active();
            let old_page = state.preview.borrow().page().unwrap().clone();
            assert!(edit_menu_enabled(hwnd, fill));
            assert!(invoke(fill), "{ext}/{variant}: grid fill confirmation");
            assert_eq!(active().revision, before.revision + 1);
            let new_page = state.preview.borrow().page().unwrap().clone();
            assert_eq!(new_page.table_cells, old_page.table_cells);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &old_page);
            let undone = active();
            command(hwnd, MenuCommand::Undo);
            assert_eq!(active(), undone);
            command(hwnd, MenuCommand::Redo);
            assert_eq!(state.preview.borrow().page().unwrap(), &new_page);
            let output = scratch.path().join(format!("saved-{variant}.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            for &(row, column, value) in inputs.iter().chain(expected) {
                assert_eq!(editor.cell_paragraph(saved, cell(row, column)), Ok(value));
            }
            assert_eq!(std::fs::read(source).unwrap(), input);

            if !DATES {
                let invalid = scratch.path().join(format!("invalid-seed.{ext}"));
                let seed = editor.open_document(&input).unwrap();
                let changed = editor.replace_cell_text(ReplaceCellText {
                    version: seed, range: CellTextRange { paragraph: cell(2, 1), bytes: 0..2 }, replacement: "문구",
                }).unwrap().version;
                let invalid_bytes = editor.encode_document(changed, format).unwrap();
                std::fs::write(&invalid, &invalid_bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(invalid.clone())));
                select();
                let before = active();
                assert!(!invoke(fill), "{ext}: a later invalid integer seed must reject the entire plan");
                command(hwnd, MenuCommand::Undo);
                assert_eq!(active(), before);
                assert_eq!(std::fs::read(invalid).unwrap(), invalid_bytes);
            }

            let stale = scratch.path().join(format!("stale-{variant}.{ext}"));
            std::fs::write(&stale, &input).unwrap();
            assert!(state.create_document_tab(hwnd, Some(stale.clone())));
            select();
            let before = active();
            let mut permissions = std::fs::metadata(&stale).unwrap().permissions();
            permissions.set_readonly(true);
            std::fs::set_permissions(&stale, permissions.clone()).unwrap();
            let observed = invoke(fill);
            permissions.set_readonly(false);
            std::fs::set_permissions(&stale, permissions).unwrap();
            assert!(!observed, "{ext}: read-only file must not show a confirmation");
            assert_eq!(active(), before);
            REPLACE_SOURCE.set(Some(stale.clone()));
            assert!(invoke(fill), "{ext}/{variant}: source replacement during confirmation");
            assert!(REPLACE_SOURCE.take().is_none());
            assert_eq!(active(), before);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(active(), before);
            assert_eq!(std::fs::read(stale).unwrap(), input);
        }
    });
}

#[test]
fn native_date_fill_rejections_preserve_files_and_table_history_in_both_formats() {
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_ENABLEDPOPUP};

    #[derive(Clone, Copy)]
    enum DuringReview { None, SwitchTab, ChangeVersion }
    thread_local! {
        static ACTION: Cell<Option<(*const Window, DuringReview)>> = const { Cell::new(None) };
        static OBSERVED: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn approve(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        let Some((window, action)) = ACTION.take() else { return };
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let window = unsafe { &*window };
        match action {
            DuringReview::None => {}
            DuringReview::SwitchTab => window.state.cycle_document_tab(owner, true),
            DuringReview::ChangeVersion => {
                click_table_cell(window, 1, 2, false);
                window.state.preview.borrow_mut().committed_unit(u16::from(b'X'));
                command(owner, MenuCommand::Undo);
                select_dates(window);
            }
        }
        OBSERVED.set(true);
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), None) };
    }
    fn attempt(window: &Window, action: DuringReview, expected_dialog: bool) {
        OBSERVED.set(false);
        ACTION.set(Some((window, action)));
        assert_ne!(unsafe { SetTimer(Some(window.hwnd), 249, 20, Some(approve)) }, 0);
        command(window.hwnd, MenuCommand::FillTableDatesMonthly);
        let _ = unsafe { KillTimer(Some(window.hwnd), 249) };
        ACTION.set(None);
        assert_eq!(OBSERVED.get(), expected_dialog);
    }
    fn select_dates(window: &Window) {
        click_table_cell(window, 0, 0, false);
        for key in [VK_F5, VK_RIGHT, VK_RIGHT] {
            shortcut(&window.state, window.hwnd, key.0, false, false);
        }
    }

    on_test_desktop("DateFillRejections", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let anchor = Paragraph { section: 0, index: 0 };
        let current = || state.preview.borrow().page_with_version().unwrap().0;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut fixture = |name, seed| {
                let initial = editor.create_document().unwrap();
                let mut version = editor.insert_table(initial, TextPosition { paragraph: anchor, byte: 0 }, 2, 3).unwrap();
                let table = editor.tables(version, anchor).unwrap()[0];
                for (row, column, replacement) in [(0, 0, seed), (0, 1, "가"), (0, 2, "나"), (1, 2, "보존")] {
                    let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                    version = editor.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                    }).unwrap().version;
                }
                let path = scratch.path().join(format!("{name}.{ext}"));
                let bytes = editor.encode_document(version, format).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                (path, bytes)
            };
            let invalid = fixture("invalid", "2023-02-29");
            let grammar = fixture("grammar", "2024-2-09");
            let overflow = fixture("overflow", "9999-11-30");
            let first = fixture("first", "2024-01-31");
            let other = fixture("other", "2024-02-29");
            let mut check_saved = |name, seed, input: &(PathBuf, Vec<u8>)| {
                let output = scratch.path().join(format!("{name}-verified.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
                let table = editor.tables(reopened, anchor).unwrap()[0];
                for (row, column, value) in [(0, 0, seed), (0, 1, "가"), (0, 2, "나"), (1, 2, "보존")] {
                    assert_eq!(editor.cell_paragraph(reopened, CellParagraph { table, row, column, paragraph: 0 }).unwrap(), value);
                }
                assert!(std::fs::read(&input.0).unwrap() == input.1);
            };

            for (name, seed, input) in [("invalid", "2023-02-29", &invalid), ("grammar", "2024-2-09", &grammar), ("overflow", "9999-11-30", &overflow)] {
                state.open_document_path(hwnd, input.0.clone());
                let original = current();
                let start = table_cell_pointer(&window, 0, 0, false);
                let end = table_cell_pointer(&window, 0, 2, false);
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(start));
                    SendMessageW(hwnd, WM_MOUSEMOVE, Some(WPARAM(1)), Some(end));
                    SendMessageW(hwnd, WM_LBUTTONUP, None, Some(end));
                }
                assert!(!edit_menu_enabled(hwnd, MenuCommand::FillTableDatesMonthly));
                attempt(&window, DuringReview::None, false);
                select_dates(&window);
                assert!(edit_menu_enabled(hwnd, MenuCommand::FillTableDatesMonthly));
                assert!(matches!(state.preview.borrow().preview_manual_table_fill(TableFillKind::Dates(TableDateStep::Months(1))),
                    Err(DocumentError::InvalidTableDate)), "{ext} {name}");
                attempt(&window, DuringReview::None, false);
                assert!(state.preview.borrow().notice().unwrap().contains("날짜 범위"));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(current(), original);
                check_saved(name, seed, input);
                if name == "invalid" {
                    click_table_cell(&window, 0, 0, false);
                    for _ in seed.bytes() { shortcut(state, hwnd, VK_LEFT.0, false, false); }
                    for _ in seed.bytes() { shortcut(state, hwnd, VK_RIGHT.0, false, true); }
                    for unit in "2024-01-31".encode_utf16() {
                        assert!(state.preview.borrow_mut().committed_unit(unit));
                    }
                    select_dates(&window);
                    let corrected = current();
                    attempt(&window, DuringReview::None, true);
                    assert_eq!(current().revision, corrected.revision + 1);
                    assert!(state.preview.borrow().page().unwrap().text.iter().any(|run| run.text == "2024-03-31"));
                    command(hwnd, MenuCommand::Undo);
                    assert!(!state.preview.borrow().page().unwrap().text.iter().any(|run| run.text == "2024-03-31"));
                }
            }

            assert!(state.create_document_tab(hwnd, Some(other.0.clone())));
            select_dates(&window);
            let other_tab = state.active_document_tab();
            let original = current();
            assert!(state.create_document_tab(hwnd, Some(first.0.clone())));
            select_dates(&window);
            assert_eq!(current().revision, original.revision);
            assert_ne!(current().document, original.document);
            attempt(&window, DuringReview::SwitchTab, true);
            assert_eq!(state.active_document_tab(), other_tab);
            assert!(state.preview.borrow().notice().unwrap().contains("문서 탭이 바뀌었습니다"));
            let other_plan = state.preview.borrow()
                .preview_table_fill(TableFillKind::Dates(TableDateStep::Months(1))).unwrap();
            assert_eq!(other_plan.values, ["2024-03-29", "2024-04-29"]);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(current(), original);
            check_saved("other", "2024-02-29", &other);
            state.cycle_document_tab(hwnd, false);
            select_dates(&window);
            let before = current();
            attempt(&window, DuringReview::ChangeVersion, true);
            assert_eq!(current().revision, before.revision + 2);
            assert!(state.preview.borrow().notice().unwrap().contains("선택이 바뀌었습니다"));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(current().revision, before.revision + 2);
            command(hwnd, MenuCommand::Redo);
            assert_eq!(current().revision, before.revision + 3);
            command(hwnd, MenuCommand::Undo);
            check_saved("first", "2024-01-31", &first);
        }
    });
}

fn answer_fill_dialog(owner: HWND, menu: MenuCommand, title: &'static str, answer: i32) {
    thread_local! { static RESPONSE: Cell<Option<(&'static str, i32)>> = const { Cell::new(None) }; }
    unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((title, answer)) = RESPONSE.get() else { return };
        let title: Vec<_> = title.encode_utf16().chain([0]).collect();
        let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }) else { return };
        RESPONSE.set(None);
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(answer as usize)), None);
        }
    }
    RESPONSE.set(Some((title, answer)));
    assert_ne!(unsafe { SetTimer(Some(owner), 126, 10, Some(respond)) }, 0);
    command(owner, menu);
    let _ = unsafe { KillTimer(Some(owner), 126) };
    assert!(RESPONSE.replace(None).is_none(), "native fill confirmation did not open");
}

pub(super) fn click_table_cell(window: &Window, row: u16, column: u16, merged: bool) {
    let point = table_cell_pointer(window, row, column, merged);
    click_cell_at(window, point);
}

pub(super) fn click_owned_table_cell(window: &Window, table: jueony_editor_native::TableAddress, row: u16, column: u16) {
    let point = table_cell_pointer_for(window, Some(table), row, column, false);
    click_cell_at(window, point);
}

fn click_cell_at(window: &Window, point: LPARAM) {
    unsafe {
        SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

pub(super) fn table_cell_pointer(window: &Window, row: u16, column: u16, merged: bool) -> LPARAM {
    table_cell_pointer_for(window, None, row, column, merged)
}

fn table_cell_pointer_for(
    window: &Window, table: Option<jueony_editor_native::TableAddress>, row: u16, column: u16, merged: bool,
) -> LPARAM {
    let state = &window.state;
    let (width, height) = state.document_viewport(window.hwnd).unwrap();
    let (x, y) = {
        let preview = state.preview.borrow();
        let page = preview.page().unwrap();
        let regions = if merged { &page.merged_cells } else { &page.table_cells };
        let bounds = regions.iter().find(|cell| table.is_none_or(|owner| cell.table == owner)
            && (cell.row, cell.column) == (row, column)).unwrap().bounds;
        let view = state.view.get().page(width, height, preview.sheet());
        let pixels = f64::from(dpi(window.hwnd)) / 96.0;
        let x = (f64::from(view.left) + (bounds.x + bounds.width / 2.0) * f64::from(view.zoom)) * pixels
            + f64::from(state.document_client_left(window.hwnd));
        let y = (f64::from(view.top) + (bounds.y + bounds.height / 2.0) * f64::from(view.zoom)) * pixels;
        (x.round() as u16, y.round() as u16 + state.tab_height.get() as u16)
    };
    LPARAM(((y as isize) << 16) | x as isize)
}

pub(super) fn edit_menu_enabled(hwnd: HWND, command: MenuCommand) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, GetSubMenu, MF_BYCOMMAND, MF_GRAYED};
    let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
    assert!(!menu.0.is_null());
    unsafe { SendMessageW(hwnd, WM_INITMENUPOPUP, Some(WPARAM(menu.0.addr())), None) };
    let state = unsafe { GetMenuState(menu, command as u32, MF_BYCOMMAND) };
    assert_ne!(state, u32::MAX);
    state & MF_GRAYED.0 == 0
}

/// Fails the test with a check that failed inside a modal file dialog hook. Such a hook runs under
/// the window procedure, where a panic would abort the test binary, so it records the failure and
/// reads as a cancelled dialog instead (`file_dialog::modal_test::HOOK_FAILURE`). A test that went
/// on and failed because of that cancel has the hook's message in its output already.
pub(crate) fn fail_on_modal_hook_failure() {
    if let Some(failure) = crate::file_dialog::modal_test::take_hook_failure() {
        panic!("modal test hook failed: {failure}");
    }
}

pub(crate) fn on_test_desktop(label: &'static str, exercise: fn(usize)) {
    let _window_class = TEST_WINDOWS.lock().unwrap_or_else(|error| error.into_inner());
    windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
        mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    configure_dpi().unwrap();
    let (address, worker_id, result) = std::thread::spawn(move || {
        let name: Vec<_> = format!("Jueony-{label}-{}", std::process::id()).encode_utf16().chain([0]).collect();
        // Read and write desktop objects and allow test windows and menus.
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null()) };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        (desktop.0.addr(), unsafe { GetCurrentThreadId() }, std::panic::catch_unwind(|| {
            crate::file_dialog::modal_test::take_hook_failure();
            exercise(desktop.0.addr());
            fail_on_modal_hook_failure();
        }))
    }).join().unwrap();
    let desktop = HANDLE(address as *mut c_void);
    // Threads that touched the desktop during the exercise, such as the input method or rendering
    // helpers, can still be leaving it after the worker has joined. CloseDesktop answers
    // ERROR_BUSY until the last one has left, so a busy desktop is retried for a short while
    // before the threads still attached are reported.
    //
    // Text services are the exception. The first isolated desktop on which text services start in
    // this process keeps their system threads, started in MSCTF.dll and msctfmonitor.dll, until the
    // process ends: they are not the test's, cannot be joined, and which test meets them depends on
    // the order the tests run in. When those are the only threads left, waiting cannot help, so the
    // handle is retained until the process exits, as the dedicated child process tests do. Any other
    // thread still attached, a test or std thread or one whose start module is unknown, still fails.
    let busy = windows::core::HRESULT::from_win32(170);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut waited = 0_u32;
    let mut text_services_only = false;
    let close = loop {
        let close = unsafe { CloseDesktop(desktop) }.ok();
        if !matches!(&close, Err(error) if error.code() == busy) {
            break close;
        }
        let snapshot = same_process_desktop_threads(desktop);
        if waited == 0 {
            eprintln!("CloseDesktop {label} busy, first snapshot: {snapshot:?}");
        }
        text_services_only = snapshot.as_ref().is_some_and(|(_, attached, _)| only_text_services(attached));
        if text_services_only || std::time::Instant::now() >= deadline {
            break close;
        }
        waited += 1;
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    if close.is_ok() && waited > 0 {
        eprintln!("CloseDesktop {label} succeeded after {waited} busy retries");
    }
    let retained = close.is_err() && text_services_only;
    if retained {
        eprintln!("CloseDesktop {label}: isolated desktop handle retained until the process exits; only system \
            text-services threads (MSCTF.dll, msctfmonitor.dll, unnamed) hold it after {waited} busy retries");
    } else if let Err(error) = &close {
        eprintln!("CloseDesktop label={label} caller={} joined_worker={worker_id} exercise_ok={} error={error}",
            unsafe { GetCurrentThreadId() }, result.is_ok());
        eprintln!("CloseDesktop {label} snapshot (desktop, attached thread with same-handle flag and name@start module, unqueryable threads): {:?}",
            same_process_desktop_threads(desktop));
    }
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    if !retained {
        close.expect("CloseDesktop must release the isolated test handle");
    }
}

/// A thread of this process attached to the desktop being closed.
struct AttachedThread {
    id: u32,
    /// Whether the thread's desktop handle is the handle being closed rather than another handle
    /// to the same desktop.
    same_handle: bool,
    /// The thread description. std and the test harness name the threads they start; the system
    /// text-services threads have none.
    name: String,
    /// The file name of the module the thread's Win32 start address is in, or `?` when unknown.
    module: String,
    start: usize,
}

impl std::fmt::Debug for AttachedThread {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.start == 0 {
            write!(formatter, "({}, {}, \"{}@{}\")", self.id, self.same_handle, self.name, self.module)
        } else {
            write!(formatter, "({}, {}, \"{}@{}+{:#x}\")", self.id, self.same_handle, self.name, self.module, self.start)
        }
    }
}

/// Whether every thread still holding a busy test desktop is a system text-services thread: it
/// has no thread name and its Win32 start address is in MSCTF.dll or msctfmonitor.dll. TSF keeps
/// these threads on the desktop where text services first started in this process until the
/// process ends. A thread the test or std started is named or starts in the test binary, and a
/// thread whose start module could not be read reports `?`, so neither passes.
fn only_text_services(attached: &[AttachedThread]) -> bool {
    !attached.is_empty() && attached.iter().all(|thread| thread.name.is_empty()
        && ["msctf.dll", "msctfmonitor.dll"].iter().any(|module| thread.module.eq_ignore_ascii_case(module)))
}

/// The threads of this process attached to `target`: each thread ID, whether its desktop handle is
/// `target` itself, and its name (std names its threads) with the module its start address is in,
/// so a busy desktop names the component that still holds it.
fn same_process_desktop_threads(target: HANDLE) -> Option<(String, Vec<AttachedThread>, Vec<u32>)> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::CloseHandle;
    const UOI_NAME: i32 = 2;
    const TH32CS_SNAPTHREAD: u32 = 4;
    #[repr(C)]
    #[derive(Default)]
    struct ThreadEntry {
        size: u32, usage: u32, thread: u32, process: u32, base_priority: i32, delta_priority: i32, flags: u32,
    }
    windows::core::link!("kernel32.dll" "system" fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE);
    windows::core::link!("kernel32.dll" "system" fn Thread32First(snapshot: HANDLE, entry: *mut ThreadEntry) -> BOOL);
    windows::core::link!("kernel32.dll" "system" fn Thread32Next(snapshot: HANDLE, entry: *mut ThreadEntry) -> BOOL);
    windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn GetUserObjectInformationW(object: HANDLE, index: i32,
        info: *mut c_void, length: u32, needed: *mut u32) -> BOOL);
    windows::core::link!("kernel32.dll" "system" fn OpenThread(access: u32, inherit: BOOL, thread: u32) -> HANDLE);
    windows::core::link!("kernel32.dll" "system" fn GetThreadDescription(thread: HANDLE, description: *mut *mut u16)
        -> windows::core::HRESULT);
    windows::core::link!("kernel32.dll" "system" fn LocalFree(memory: *mut c_void) -> *mut c_void);
    windows::core::link!("ntdll.dll" "system" fn NtQueryInformationThread(thread: HANDLE, class: u32,
        information: *mut c_void, length: u32, returned: *mut u32) -> i32);
    windows::core::link!("kernel32.dll" "system" fn GetModuleHandleExW(flags: u32, address: *const c_void,
        module: *mut *mut c_void) -> BOOL);
    windows::core::link!("kernel32.dll" "system" fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32);
    // The thread's name, the file name of its start module (`?` when unknown) and its start address.
    let describe = |thread: u32| -> (String, String, usize) {
        const QUERY_INFORMATION: u32 = 0x0040;
        const QUERY_LIMITED_INFORMATION: u32 = 0x0800;
        const WIN32_START_ADDRESS: u32 = 9;
        const FROM_ADDRESS_UNCHANGED_REFCOUNT: u32 = 0x4 | 0x2;
        let handle = unsafe { OpenThread(QUERY_INFORMATION | QUERY_LIMITED_INFORMATION, BOOL(0), thread) };
        if handle.0.is_null() || handle.is_invalid() {
            return (String::new(), "?".to_owned(), 0);
        }
        let mut name = String::new();
        let mut text: *mut u16 = std::ptr::null_mut();
        if unsafe { GetThreadDescription(handle, &mut text) }.is_ok() && !text.is_null() {
            let length = (0_usize..).take_while(|&index| unsafe { *text.add(index) } != 0).count();
            name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) });
            unsafe { LocalFree(text.cast()); }
        }
        let mut start = 0_usize;
        let status = unsafe {
            NtQueryInformationThread(handle, WIN32_START_ADDRESS, (&mut start as *mut usize).cast(),
                std::mem::size_of::<usize>() as u32, std::ptr::null_mut())
        };
        let mut module_name = "?".to_owned();
        if status >= 0 && start != 0 {
            let mut module: *mut c_void = std::ptr::null_mut();
            if unsafe { GetModuleHandleExW(FROM_ADDRESS_UNCHANGED_REFCOUNT, start as *const c_void, &mut module) }.as_bool() {
                let mut path = [0_u16; 260];
                let length = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
                let path = String::from_utf16_lossy(&path[..length.min(path.len())]);
                module_name = path.rsplit('\\').next().unwrap_or(&path).to_owned();
            }
        } else {
            start = 0;
        }
        unsafe { let _ = CloseHandle(handle); }
        (name, module_name, start)
    };
    let name = |desktop: HANDLE| {
        let mut value = [0_u16; 256];
        let mut needed = 0;
        unsafe { GetUserObjectInformationW(desktop, UOI_NAME, value.as_mut_ptr().cast(),
            std::mem::size_of_val(&value) as u32, &mut needed) }.as_bool().then(|| {
                let end = value.iter().position(|&unit| unit == 0).unwrap_or(value.len());
                String::from_utf16_lossy(&value[..end])
            })
    };
    let target_name = name(target)?;
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot.is_invalid() { return None; }
    let size = std::mem::size_of::<ThreadEntry>() as u32;
    let mut entry = ThreadEntry { size, ..ThreadEntry::default() };
    let mut attached = Vec::new();
    let mut unavailable = Vec::new();
    let mut more = unsafe { Thread32First(snapshot, &mut entry) }.as_bool();
    while more {
        if entry.size >= 16 && entry.process == std::process::id() {
            let desktop = unsafe { GetThreadDesktop(entry.thread) };
            match name(desktop) {
                Some(name) if name == target_name => {
                    let (name, module, start) = describe(entry.thread);
                    attached.push(AttachedThread { id: entry.thread, same_handle: desktop.0 == target.0, name, module, start });
                }
                Some(_) => (),
                None => unavailable.push(entry.thread),
            }
        }
        entry.size = size;
        more = unsafe { Thread32Next(snapshot, &mut entry) }.as_bool();
    }
    unsafe { CloseHandle(snapshot) }.ok()?;
    Some((target_name, attached, unavailable))
}

fn exercise_document_view(desktop: usize) {
    use jueony_editor_native::view_preferences::ZoomPercent;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand};
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};

    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    assert_eq!(state.preview.borrow().page().unwrap().index, 0);
    super::tests::verify_startup_view(&window);
    super::tests::verify_recent_documents(&window);

    let scratch = tempfile::tempdir().unwrap();
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    let WorkspaceChange::WorkspaceCreated(first_workspace) =
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "첫 업무" }).unwrap() else { panic!("workspace") };
    let WorkspaceChange::WorkspaceCreated(second_workspace) =
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "둘째 업무" }).unwrap() else { panic!("workspace") };
    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first_workspace }).unwrap();
    state.load_view_profile(profile.clone());
    let first = scratch.path().join("첫 문서.hwp");
    let second = scratch.path().join("둘째 문서.hwpx");
    let encode = |text: &str, format| {
        let mut editor = jueony_editor_native::open();
        let version = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version, replacement: text, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        }).unwrap();
        editor.encode_document(version, format).unwrap()
    };
    std::fs::write(&first, encode("한📝글", DocumentFormat::Hwp)).unwrap();
    std::fs::write(&second, encode("다른 문서", DocumentFormat::Hwpx)).unwrap();
    state.open_document_path(hwnd, first.clone());
    let zoom = ViewPreferences::Percent(ZoomPercent::new(200).unwrap());
    state.change_view(hwnd, |view, width, height, sheet| {
        *view = View::from_preference(zoom);
        view.scroll(1.0, 2.0, width, height, sheet);
    });
    let scroll = state.view.get().saved_scroll();
    shortcut(state, hwnd, VK_RIGHT.0, false, false);
    shortcut(state, hwnd, VK_RIGHT.0, false, false);
    shortcut(state, hwnd, VK_LEFT.0, false, true);
    let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
    assert_ne!(selection.start, selection.end);
    assert!(state.create_document_tab(hwnd, Some(second.clone())));
    assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
    shortcut(state, hwnd, VK_TAB.0, true, true);
    assert_eq!(state.view.get().saved_scroll(), scroll);
    assert_scope(&window, desktop, &first, "한📝글", 0);
    command(hwnd, MenuCommand::CloseTab);
    assert_scope(&window, desktop, &second, "다른 문서", 0);

    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: second_workspace }).unwrap();
    assert!(state.create_document_tab(hwnd, Some(first.clone())));
    assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
    assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, crate::text_store::Selection::caret(0));
    command(hwnd, MenuCommand::CloseTab);
    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first_workspace }).unwrap();
    assert!(state.create_document_tab(hwnd, Some(first.clone())));
    assert_scope(&window, desktop, &first, "한📝글", 1);
    assert_eq!(state.view.get().preference(), zoom);
    assert_eq!(state.view.get().saved_scroll(), scroll);
    assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
    let (_, carets) = state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
    assert!(carets.iter().any(|caret| caret.position == selection.start));
    command(hwnd, MenuCommand::CloseTab);

    std::fs::write(&first, encode("새😀문", DocumentFormat::Hwp)).unwrap();
    assert!(state.create_document_tab(hwnd, Some(first.clone())));
    assert_scope(&window, desktop, &first, "새😀문", 1);
    assert_eq!(state.view.get().preference(), zoom);
    assert_eq!(state.view.get().saved_scroll(), scroll);
    assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, crate::text_store::Selection::caret(0));
    let store = ViewPreferencesStore::open_document(
        &profile.ensure().unwrap(), first_workspace, &first.canonicalize().unwrap(),
    ).unwrap();
    store.save(&store.load().unwrap(), ViewPreferences::ActualSize).unwrap();
    state.persist_document_view();
    assert_eq!(store.load().unwrap().value(), Some(ViewPreferences::ActualSize));
}

fn exercise_tabs(desktop: usize) {
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    assert!(state.tab_height.get() > 0);

    let scratch = tempfile::tempdir().unwrap();
    let recovery = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
    state.recovery.replace(Some(AutoRecovery::new(recovery.clone())));
    let first = scratch.path().join("첫 탭.hwp");
    let second = scratch.path().join("둘째 탭.hwpx");
    let mut editor = jueony_editor_native::open();
    for path in [&first, &second] {
        let document = editor.create_document().unwrap();
        editor.save_new_file(document, path.clone()).unwrap();
    }
    state.open_document_path(hwnd, first.clone());
    write_text(hwnd, "첫📝");
    command(hwnd, MenuCommand::ActualSize);
    shortcut(state, hwnd, VK_LEFT.0, false, true);
    let first_selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
    assert_ne!(first_selection.start, first_selection.end);
    assert!(state.create_document_tab(hwnd, Some(second.clone())));
    write_text(hwnd, "둘");
    assert_scope(&window, desktop, &second, "둘", 1);
    verify_recovery(&window, &recovery);

    command(hwnd, MenuCommand::NewTab);
    assert!(state.preview.borrow().file_path().is_none());
    assert_eq!(tab_index(hwnd), 2);
    shortcut(state, hwnd, VK_TAB.0, true, false);
    assert_scope(&window, desktop, &first, "첫📝", 0);
    shortcut(state, hwnd, VK_TAB.0, true, true);
    assert!(state.preview.borrow().file_path().is_none());
    assert_eq!(tab_index(hwnd), 2);
    shortcut(state, hwnd, VK_W.0, true, false);
    assert_scope(&window, desktop, &second, "둘", 1);

    shortcut(state, hwnd, VK_TAB.0, true, false);
    assert_scope(&window, desktop, &first, "첫📝", 0);
    assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, first_selection);
    assert!(!state.view.get().page(1100.0, 850.0, state.preview.borrow().sheet()).fit);
    shortcut(state, hwnd, VK_TAB.0, true, true);
    assert_scope(&window, desktop, &second, "둘", 1);
    assert!(state.view.get().page(1100.0, 850.0, state.preview.borrow().sheet()).fit);

    let strip = strip(hwnd);
    let mut rect = RECT::default();
    assert_ne!(unsafe { SendMessageW(strip, TCM_GETITEMRECT, Some(WPARAM(0)),
        Some(LPARAM(std::ptr::from_mut(&mut rect).expose_provenance() as isize))) }.0, 0);
    let point = LPARAM((((rect.top + rect.bottom) / 2) << 16 | ((rect.left + rect.right) / 2)) as isize);
    unsafe {
        SendMessageW(strip, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(strip, WM_LBUTTONUP, None, Some(point));
    }
    assert_scope(&window, desktop, &first, "첫📝", 0);

    assert!(state.preview.borrow().has_unsaved_changes());
    cancel_next_confirmation(hwnd);
    command(hwnd, MenuCommand::CloseTab);
    assert!(unsafe { KillTimer(Some(hwnd), CANCEL_TIMER_ID) }.is_err(), "close confirmation did not open");
    assert_scope(&window, desktop, &first, "첫📝", 0);
    command(hwnd, MenuCommand::Undo);
    command(hwnd, MenuCommand::Undo);
    assert_scope(&window, desktop, &first, "", 0);
    shortcut(state, hwnd, VK_TAB.0, true, false);
    assert_scope(&window, desktop, &second, "둘", 1);
    let first_bytes = std::fs::read(&first).unwrap();
    let second_bytes = std::fs::read(&second).unwrap();
    command(hwnd, MenuCommand::Save);
    assert_eq!(std::fs::read(&first).unwrap(), first_bytes);
    assert_ne!(std::fs::read(&second).unwrap(), second_bytes);
    command(hwnd, MenuCommand::CloseTab);
    assert_scope(&window, desktop, &first, "", 0);
    shortcut(state, hwnd, VK_TAB.0, true, false);
    assert_scope(&window, desktop, &first, "", 0);
}

fn verify_recovery(window: &Window, profile: &ProfileDirectory) {
    use jueony_editor_native::{DocumentFormat, DraftRecovery, Paragraph};

    let state = &window.state;
    let now = Instant::now();
    let poll = |now| {
        state.poll_background_tabs(now);
        let mut recovery = state.recovery.borrow_mut();
        let preview = state.preview.borrow();
        recovery.as_mut().unwrap().poll(now, preview.dirty_version(), |version| preview.recovery_snapshot(version));
    };
    poll(now);
    poll(now + Duration::from_secs(4));
    let directory = profile.ensure().unwrap();
    let store = DraftRecovery::open(&directory).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let drafts = loop {
        let drafts = store.drafts().unwrap();
        if drafts.len() == 2 {
            break drafts;
        }
        assert!(Instant::now() < deadline, "two separate recovery entries did not appear");
        std::thread::sleep(Duration::from_millis(10));
    };
    let restored: std::collections::BTreeSet<_> = drafts.iter().map(|id| {
        let mut editor = jueony_editor_native::open();
        let snapshot = store.read(id).unwrap().unwrap();
        let version = snapshot.restore(&mut editor).unwrap();
        let text = editor.paragraph(version, Paragraph { section: 0, index: 0 }).unwrap();
        assert_eq!(snapshot.format(), if text == "첫📝" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx });
        text.to_owned()
    }).collect();
    assert_eq!(restored, ["둘".to_owned(), "첫📝".to_owned()].into());
}

fn assert_scope(window: &Window, desktop: usize, path: &std::path::Path, text: &str, index: isize) {
    let state = &window.state;
    assert_eq!(state.preview.borrow().file_path(), Some(path));
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, text);
    assert_eq!(tab_index(window.hwnd), index);
    assert_eq!(String::from_utf16(&state.tsf.borrow().as_ref().unwrap().staging_view().0).unwrap(), text);
    state.first_frame.set(false);
    invalidate(window.hwnd);
    window.draw_initial_frame().unwrap();
    let (viewport, _) = state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
    let mut origin = POINT::default();
    assert!(unsafe { ClientToScreen(window.hwnd, &mut origin) }.as_bool());
    assert_eq!(viewport.unwrap().top, origin.y + state.tab_height.get() as i32);
    let page = state.accessibility.borrow().as_ref().unwrap().hwnd();
    let mut value = vec![0; unsafe { GetWindowTextLengthW(page) } as usize + 1];
    let len = unsafe { GetWindowTextW(page, &mut value) } as usize;
    assert_eq!(String::from_utf16(&value[..len]).unwrap(), text);
    assert_eq!(automation_value(desktop, page), text);
}

fn automation_value(desktop: usize, page: HWND) -> String {
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    let address = page.0.addr();
    let reader = std::thread::spawn(move || unsafe {
        assert!(SetThreadDesktop(HANDLE(desktop as *mut c_void)).as_bool());
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let value = {
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let element = client.ElementFromHandle(HWND(std::ptr::without_provenance_mut(address))).unwrap();
            let pattern: IUIAutomationValuePattern = element.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
            assert!(pattern.CurrentIsReadOnly().unwrap().as_bool());
            pattern.CurrentValue().unwrap().to_string()
        };
        CoUninitialize();
        value
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !reader.is_finished() {
        assert!(Instant::now() < deadline, "UI Automation timed out");
        let mut message = MSG::default();
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    reader.join().unwrap()
}

fn strip(hwnd: HWND) -> HWND {
    unsafe { FindWindowExW(Some(hwnd), None, WC_TABCONTROLW, PCWSTR::null()) }.unwrap()
}

#[test]
fn nr16_native_tab_items_follow_editor_shortcuts_and_strip_replacement() {
    on_worker_desktop("nr16_native_tab_items_follow_editor_shortcuts_and_strip_replacement", || {
        use jueony_editor_native::{Paragraph, ReplaceText, TextRange};
        use sha2::{Digest, Sha256};
        use windows::Win32::UI::Accessibility::UIA_E_PROXYASSEMBLYNOTLOADED;

        let scratch = tempfile::tempdir().unwrap();
        let names = ["첫 탭 📝.hwp", "둘째 탭 📘.hwpx"];
        let sentinels = ["첫 문서 NR16 A", "둘째 문서 NR16 B"];
        let paths = names.map(|name| scratch.path().join(name));
        let mut editor = jueony_editor_native::open();
        for (path, sentinel) in paths.iter().zip(sentinels) {
            let blank = editor.create_document().unwrap();
            let document = editor.replace_text(ReplaceText {
                version: blank,
                range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: sentinel,
            }).unwrap();
            editor.save_new_file(document, path.clone()).unwrap();
        }
        let hashes = || paths.each_ref().map(|path| Sha256::digest(std::fs::read(path).unwrap()));
        let original_hashes = hashes();

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.open_document_path(hwnd, paths[0].clone());
        state.enable_document_tabs(hwnd).unwrap();
        let a = state.active_document_tab().unwrap();
        assert!(state.create_document_tab(hwnd, Some(paths[1].clone())));
        let b = state.active_document_tab().unwrap();
        assert_ne!(a, b);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        shortcut(state, hwnd, VK_TAB.0, true, true);
        let pair_strip = strip(hwnd);

        let (requests, replies, worker) = nr16_tab_uia_worker();
        let query = |control: HWND| {
            requests.send(control.0.addr()).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match replies.try_recv() {
                    Ok(snapshot) => break snapshot,
                    Err(std::sync::mpsc::TryRecvError::Empty) => nr16_pump_uia(deadline),
                    Err(error) => panic!("NR-16 UIA worker disconnected: {error}"),
                }
            }
        };
        let assert_items = |items: Vec<(String, bool)>, labels: &[&str], selected: usize| {
            let expected: Vec<_> = labels.iter().enumerate()
                .map(|(index, name)| (name.to_string(), index == selected))
                .collect();
            assert_eq!(items, expected);
        };
        let assert_page = |id, sentinel: &str| {
            assert_eq!(state.active_document_tab(), Some(id));
            assert!(!state.preview.borrow().has_unsaved_changes());
            state.first_frame.set(false);
            invalidate(hwnd);
            window.draw_initial_frame().unwrap();
            let page = state.accessibility.borrow().as_ref().unwrap().hwnd();
            let mut text = vec![0; unsafe { GetWindowTextLengthW(page) } as usize + 1];
            let length = unsafe { GetWindowTextW(page, &mut text) } as usize;
            assert_eq!(String::from_utf16(&text[..length]).unwrap(), sentinel);
        };

        assert_page(a, sentinels[0]);
        let proxy_available = match query(pair_strip) {
            Ok(items) => {
                assert_items(items, &names, 0);
                true
            }
            Err(error) if error.code().0 == UIA_E_PROXYASSEMBLYNOTLOADED as i32 => false,
            Err(error) => panic!("NR-16 initial native tab UIA query failed: {error}"),
        };
        let check_items = |control, labels: &[&str], selected| {
            if proxy_available {
                assert_items(query(control).expect("query live native tab items"), labels, selected);
            }
        };

        shortcut(state, hwnd, VK_TAB.0, true, false);
        assert_eq!(strip(hwnd), pair_strip);
        assert_page(b, sentinels[1]);
        check_items(pair_strip, &names, 1);
        shortcut(state, hwnd, VK_TAB.0, true, true);
        assert_eq!(strip(hwnd), pair_strip);
        assert_page(a, sentinels[0]);
        check_items(pair_strip, &names, 0);

        command(hwnd, MenuCommand::NewTab);
        let added = state.active_document_tab().unwrap();
        assert!(added != a && added != b);
        let expanded_strip = strip(hwnd);
        assert_ne!(expanded_strip, pair_strip);
        assert!(!unsafe { IsWindow(Some(pair_strip)) }.as_bool());
        assert_page(added, "");
        let untitled = format!("빈 문서 {}", added.get());
        check_items(expanded_strip, &[names[0], names[1], &untitled], 2);

        command(hwnd, MenuCommand::CloseTab);
        let remaining_strip = strip(hwnd);
        assert_ne!(remaining_strip, expanded_strip);
        assert!(!unsafe { IsWindow(Some(expanded_strip)) }.as_bool());
        assert_page(b, sentinels[1]);
        check_items(remaining_strip, &names, 1);
        assert_eq!(hashes(), original_hashes);

        drop(requests);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !worker.is_finished() {
            nr16_pump_uia(deadline);
        }
        worker.join().unwrap();
        if proxy_available {
            println!("NR-16 VERIFIED: native TabItem names and SelectionItem.IsSelected");
        } else {
            println!("NR-16 UNVERIFIED: Windows reported UIA_E_PROXYASSEMBLYNOTLOADED");
        }
    });
}

type Nr16TabSnapshot = windows::core::Result<Vec<(String, bool)>>;

fn nr16_tab_uia_worker() -> (
    std::sync::mpsc::Sender<usize>,
    std::sync::mpsc::Receiver<Nr16TabSnapshot>,
    std::thread::JoinHandle<()>,
) {
    windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
    assert!(!desktop.is_invalid());
    let desktop = desktop.0.addr();
    let (requests, work) = std::sync::mpsc::channel();
    let (results, replies) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || unsafe {
        assert!(SetThreadDesktop(HANDLE(std::ptr::without_provenance_mut(desktop))).as_bool());
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        {
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            for address in work {
                let snapshot = nr16_tab_items(&client, HWND(std::ptr::without_provenance_mut(address)));
                if results.send(snapshot).is_err() {
                    break;
                }
            }
        }
        CoUninitialize();
    });
    (requests, replies, worker)
}

fn nr16_tab_items(client: &IUIAutomation, control: HWND) -> Nr16TabSnapshot {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationSelectionItemPattern, TreeScope_Children, UIA_SelectionItemPatternId,
        UIA_TabControlTypeId, UIA_TabItemControlTypeId,
    };

    unsafe {
        let strip = client.ElementFromHandle(control)?;
        assert_eq!(strip.CurrentNativeWindowHandle()?.0.addr(), control.0.addr());
        assert_eq!(strip.CurrentControlType()?, UIA_TabControlTypeId);
        let children = strip.FindAll(TreeScope_Children, &client.CreateTrueCondition()?)?;
        let mut items = Vec::new();
        for index in 0..children.Length()? {
            let item = children.GetElement(index)?;
            if item.CurrentControlType()? == UIA_TabItemControlTypeId {
                let pattern: IUIAutomationSelectionItemPattern =
                    item.GetCurrentPatternAs(UIA_SelectionItemPatternId)?;
                items.push((item.CurrentName()?.to_string(), pattern.CurrentIsSelected()?.as_bool()));
            }
        }
        Ok(items)
    }
}

fn nr16_pump_uia(deadline: Instant) {
    assert!(Instant::now() < deadline, "NR-16 UIA worker timed out");
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        assert!(Instant::now() < deadline, "NR-16 UIA worker timed out while pumping messages");
        unsafe { DispatchMessageW(&message) };
    }
    std::thread::sleep(Duration::from_millis(5));
}

fn tab_index(hwnd: HWND) -> isize {
    unsafe { SendMessageW(strip(hwnd), TCM_GETCURSEL, None, None) }.0
}

fn write_text(hwnd: HWND, text: &str) {
    for unit in text.encode_utf16() {
        unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
}

fn command(hwnd: HWND, command: MenuCommand) {
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
}

pub(super) fn shortcut(state: &WindowState, hwnd: HWND, key: u16, control: bool, shift: bool) {
    let mut saved = [0; 256];
    unsafe { GetKeyboardState(&mut saved).unwrap() };
    let mut keys = saved;
    keys[VK_CONTROL.0 as usize] = if control { 0x80 } else { 0 };
    keys[VK_SHIFT.0 as usize] = if shift { 0x80 } else { 0 };
    let message = MSG { hwnd, message: WM_KEYDOWN, wParam: WPARAM(key.into()), lParam: LPARAM(1), ..MSG::default() };
    unsafe {
        SetKeyboardState(&keys).unwrap();
        let handled = control && state.route_tsf_key(&message);
        if !handled {
            DispatchMessageW(&message);
        }
        SetKeyboardState(&saved).unwrap();
        assert!(!handled);
    }
}

fn cancel_next_confirmation(owner: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
    unsafe extern "system" fn cancel(owner: HWND, _: u32, id: usize, _: u32) {
        if let Ok(popup) = unsafe { FindWindowExW(None, None, w!("#32770"), w!("Jueony")) } {
            unsafe {
                let _ = KillTimer(Some(owner), id);
                let _ = PostMessageW(Some(popup), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0));
            }
        }
    }
    assert_ne!(unsafe { SetTimer(Some(owner), CANCEL_TIMER_ID, 10, Some(cancel)) }, 0);
}

#[test]
fn r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab() {
    on_worker_desktop(
        "r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab",
        || r12_check_window_close_preserves_chat_focus(false),
    );
}

#[test]
fn r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab() {
    on_worker_desktop(
        "r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab",
        || r12_check_window_close_preserves_chat_focus(true),
    );
}

fn r12_check_window_close_preserves_chat_focus(save: bool) {
    use jueony_editor_native::workspaces::WorkspaceCommand;
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
    let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
    let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
    WorkspaceStore::open(&workspaces).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "종료 초점 검사" }).unwrap();
    let mut author = jueony_editor_native::open();
    let blank = author.create_document().unwrap();
    let seeded = author.replace_text(jueony_editor_native::ReplaceText {
        version: blank,
        range: jueony_editor_native::TextRange {
            paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 },
            bytes: 0..0,
        },
        replacement: "close body",
    }).unwrap();
    for (extension, format) in [
        ("hwp", jueony_editor_native::DocumentFormat::Hwp),
        ("hwpx", jueony_editor_native::DocumentFormat::Hwpx),
    ] {
        let bytes = author.encode_document(seeded, format).unwrap();
        let source = scratch.path().join(format!("parked.{extension}"));
        std::fs::write(&source, &bytes).unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(profile.clone());
        state.enable_document_tabs(hwnd).unwrap();
        state.open_document_path(hwnd, source.clone());
        assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()), "{extension}: bound source opened");
        assert!(state.document_file_session().save_dialog_target(false).is_none(), "{extension}: bound save must not open Save As");
        let original = state.preview.borrow().paragraph_snapshot().unwrap().text.to_owned();
        assert_eq!(original, "close body", "{extension}: seed opened");
        unsafe {
            let _ = ShowWindow(hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOW);
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')), "{extension}: committed input");
        let dirty = state.active_document_tab().unwrap();
        let edit_version = state.preview.borrow().document_version();
        assert!(state.preview.borrow().has_unsaved_changes(), "{extension}: dirty before parking");
        println!("R12 {extension} save={save}: dirty fixture ready");
        assert!(state.create_document_tab(hwnd, None));
        let initial = state.active_document_tab();
        unsafe {
            SetWindowPos(hwnd, None, 0, 0, 1100 * dpi(hwnd) as i32 / 96, 740, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
        }
        command(hwnd, MenuCommand::WorkspaceChatPane);
        assert!(state.focus_chat_splitter(hwnd));
        let chat_focus = unsafe { GetFocus() };
        assert_ne!(chat_focus, hwnd);
        assert!(!chat_focus.0.is_null());
        let lock = if save {
            r12_close_trace(format_args!("{extension}: acquiring source lock"));
            // Match G097: allow read/write opens for identity checks and deny deletion for atomic replacement.
            let lock = std::fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{extension}: locked source remains readable");
            r12_close_trace(format_args!("{extension}: bound source is readable with delete sharing denied"));
            Some(lock)
        } else {
            cancel_next_confirmation(hwnd);
            None
        };
        if save {
            // The shared watchdog cancels a dialog nothing answers for 20 s and records which one,
            // so the hard exit below only catches a close path that stops pumping messages.
            let modal_watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd,
                || "R12 locked close expected the save question, then the refused save's file error".to_owned());
            let (finished, waiting) = std::sync::mpsc::channel();
            let watchdog = std::thread::spawn(move || {
                if matches!(waiting.recv_timeout(std::time::Duration::from_secs(45)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout))
                {
                    r12_close_trace(format_args!("{extension}: WM_CLOSE timed out after 45 seconds"));
                    // The isolated runner executes this scenario in a dedicated child.
                    std::process::exit(124);
                }
            });
            r12_close_trace(format_args!("{extension}: sending WM_CLOSE"));
            drive_locked_close_dialogs(hwnd, || unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); });
            let _ = finished.send(());
            watchdog.join().unwrap();
            drop(modal_watchdog);
            r12_close_trace(format_args!("{extension}: WM_CLOSE returned"));
            fail_on_modal_hook_failure();
        } else {
            unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        }
        println!("R12 {extension} save={save}: WM_CLOSE returned");
        if save {
            assert_eq!(R12_LOCKED_CLOSE_DIALOGS.take(), 2, "{extension}: save approval and file error");
            // The bound save publishes through a transacted move. A target held without delete
            // sharing can refuse it as a denied access or a failed write, and a volume without
            // transactions refuses atomic saves; each leaves the file and the binding unchanged.
            let refusals = [FileError::PermissionDenied, FileError::WriteFailed, FileError::AtomicSaveUnavailable]
                .map(file_error_message);
            let error = R12_LOCKED_CLOSE_ERROR.take();
            assert!(error.as_deref().is_some_and(|text| refusals.contains(&text)),
                "{extension}: the refused save reported {error:?}");
        } else {
            assert!(unsafe { KillTimer(Some(hwnd), CANCEL_TIMER_ID) }.is_err());
        }
        drop(lock);
        assert!(unsafe { IsWindow(Some(hwnd)).as_bool() });
        assert_eq!(state.active_document_tab(), initial);
        assert_eq!(unsafe { GetFocus() }, chat_focus, "{extension}");
        {
            let tabs = state.tabs.borrow();
            let parked = tabs.as_ref().unwrap().session.parked_preview(dirty).unwrap();
            assert_eq!(parked.document_version(), edit_version);
            assert!(parked.has_unsaved_changes());
        }
        state.change_tab_during_test_prompt(hwnd);
        assert_eq!(state.active_document_tab(), Some(dirty));
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, original);
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
    crate::profile_directory::MACRO_TEST_PROFILE.take();
}

thread_local! {
    static R12_LOCKED_CLOSE_DIALOGS: Cell<u8> = const { Cell::new(0) };
    /// The message of the file error box the locked close answered.
    static R12_LOCKED_CLOSE_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    static R12_LOCKED_CLOSE_TRACE: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn trace_r12_close(message: std::fmt::Arguments<'_>) {
    if R12_LOCKED_CLOSE_TRACE.get() {
        r12_close_trace(message);
    }
}

fn r12_close_trace(message: std::fmt::Arguments<'_>) {
    use std::io::Write;
    // Write directly to the inherited stderr so the worker's harness cannot
    // buffer these stages until completion.
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "R12 locked close: {message}");
    let _ = stderr.flush();
}

fn drive_locked_close_dialogs(owner: HWND, invoke: impl FnOnce()) {
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_CHILD, GW_HWNDNEXT, GW_OWNER, GetClassNameW, GetDlgItem, GetWindow,
        GetWindowThreadProcessId, IDCANCEL, IDOK, IDYES, IsWindowVisible, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
        WM_GETTEXT,
    };
    windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> windows::Win32::Foundation::HANDLE);
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: windows::Win32::Foundation::HANDLE) -> windows::core::BOOL);

    const SAVE_QUESTION: &str = "저장하지 않은 변경 사항이 있습니다. 현재 문서를 저장하시겠습니까?";
    struct Probe { owner: HWND, step: u8, answered: Option<HWND>, error: Option<String> }
    fn text(window: HWND) -> String {
        let mut buffer = [0u16; 256];
        let mut length = 0;
        let result = unsafe { SendMessageTimeoutW(window, WM_GETTEXT, WPARAM(buffer.len()),
            LPARAM(buffer.as_mut_ptr() as isize), SMTO_ABORTIFHUNG, 200, Some(&mut length)) };
        if result.0 == 0 { return String::new(); }
        String::from_utf16_lossy(&buffer[..length.min(buffer.len())])
    }
    fn is_static(window: HWND) -> bool {
        let mut class = [0u16; 16];
        let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
        String::from_utf16_lossy(&class[..length]).eq_ignore_ascii_case("Static")
    }

    unsafe extern "system" fn visit(dialog: HWND, data: LPARAM) -> windows::core::BOOL {
        let probe = unsafe { &mut *(data.0 as *mut Probe) };
        // A box answered on an earlier poll can stay, hidden, until its modal loop ends.
        if probe.answered == Some(dialog) || !unsafe { IsWindowVisible(dialog) }.as_bool()
            || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(probe.owner) || text(dialog) != "Jueony"
        {
            return true.into();
        }
        let button = if probe.step == 0 { IDYES } else { IDOK };
        let mut children = unsafe { GetWindow(dialog, GW_CHILD) };
        while let Ok(child) = children {
            let message = text(child);
            // Step 0 is the exact save question. Step 1 is whichever file error the refused save
            // reports; the test checks that text once WM_CLOSE returns.
            let found = if probe.step == 0 {
                message == SAVE_QUESTION
            } else {
                !message.is_empty() && message != SAVE_QUESTION && is_static(child)
            };
            if found {
                // MB_OK may expose its sole confirmation button as control ID 2.
                let control = unsafe { GetDlgItem(Some(dialog), button.0) }.map(|control| (button, control))
                    .or_else(|error| {
                        if probe.step != 1 { return Err(error); }
                        unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.map(|control| (IDCANCEL, control))
                    });
                let Ok((button, control)) = control else { return true.into() };
                r12_close_trace(format_args!("owned dialog step {}: {message}", probe.step));
                let result = unsafe { SendMessageTimeoutW(dialog, WM_COMMAND, WPARAM(button.0 as usize),
                    LPARAM(control.0 as isize), SMTO_ABORTIFHUNG, 500, None) };
                if result.0 != 0 {
                    probe.answered = Some(dialog);
                    if probe.step == 1 {
                        probe.error = Some(message);
                    }
                    probe.step += 1;
                }
                return false.into();
            }
            children = unsafe { GetWindow(child, GW_HWNDNEXT) };
        }
        true.into()
    }

    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    let owner_address = owner.0 as usize;
    let (stop, stopped) = std::sync::mpsc::channel();
    let driver = std::thread::spawn(move || {
        let original = unsafe { GetThreadDesktop(GetWindowThreadProcessId(HWND(owner_address as _), None)) };
        assert!(!original.is_invalid());
        assert!(unsafe { SetThreadDesktop(original) }.as_bool());
        let mut probe = Probe { owner: HWND(owner_address as _), step: 0, answered: None, error: None };
        while probe.step < 2 {
            match stopped.recv_timeout(std::time::Duration::from_millis(20)) {
                Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            unsafe {
                let _ = EnumThreadWindows(thread, Some(visit), LPARAM(std::ptr::from_mut(&mut probe) as isize));
            }
        }
        (probe.step, probe.error)
    });
    R12_LOCKED_CLOSE_DIALOGS.set(0);
    R12_LOCKED_CLOSE_ERROR.set(None);
    R12_LOCKED_CLOSE_TRACE.set(true);
    invoke();
    let _ = stop.send(());
    R12_LOCKED_CLOSE_TRACE.set(false);
    let (answered, error) = driver.join().unwrap();
    R12_LOCKED_CLOSE_DIALOGS.set(answered);
    R12_LOCKED_CLOSE_ERROR.set(error);
}

#[test]
#[ignore = "requires a local CLI and permission to create a Win32 test desktop"]
fn native_administrative_merged_and_single_cell_selection_is_read_only() {
    use jueony_editor_native::{
        CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, DocumentSourceLocation,
        Paragraph, ReplaceCellText,
    };

    on_test_desktop("AdministrativeCellSelection", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let cli = std::path::PathBuf::from(std::env::var_os("JUEONY_G124_CLI").expect("local jueony-doc.exe"));
        let output = std::path::PathBuf::from(std::env::var_os("JUEONY_G124_OUTPUT").expect("new evidence directory"));
        let fixture = std::path::PathBuf::from(std::env::var_os("JUEONY_G124_FIXTURE").expect("synthetic HWPX seed"));
        let template = std::fs::read(&fixture).unwrap();
        std::fs::create_dir(&output).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mut editor = jueony_editor_native::open();
        let cell = |table, row, column| CellParagraph { table, row, column, paragraph: 0 };

        let point = |x: f64, y: f64| {
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let view = state.view.get().page(width, height, state.preview.borrow().sheet());
            let scale = f64::from(dpi(hwnd)) / 96.0;
            let x = ((f64::from(view.left) + x * f64::from(view.zoom)) * scale).round() as u16
                + state.document_client_left(hwnd) as u16;
            let y = ((f64::from(view.top) + y * f64::from(view.zoom)) * scale).round() as u16
                + state.tab_height.get() as u16;
            LPARAM(((y as isize) << 16) | x as isize)
        };
        let click = |point| unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
            SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
        };

        for (format, ext, text) in [(DocumentFormat::Hwp, "hwp", "한칸🧩끝"),
            (DocumentFormat::Hwpx, "hwpx", "다른한칸🙂끝")] {
            let seed = editor.open_document(&template).unwrap();
            let tables: Vec<_> = (0..12).filter_map(|index| editor.tables(seed, Paragraph { section: 0, index }).ok())
                .flatten().collect();
            let [many, single] = tables.as_slice() else { panic!("expected two table owners") };
            let source = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell(*single, 0, 0), bytes: 0.."원래한칸".len() },
                replacement: text,
            }).unwrap().version;
            let bytes = editor.encode_document(source, format).unwrap();
            let file = output.join(format!("selection.{ext}"));
            std::fs::write(&file, &bytes).unwrap();
            let source = editor.open_file(file.clone()).unwrap();
            let layout = editor.page_layout(source, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            let page = &layout.pages[0];
            assert_eq!((page.tables.len(), page.merged_cells.len(), page.table_cells.len()), (2, 5, 3));
            for command in ["inspect", "audit"] {
                let reply = std::process::Command::new(&cli).arg(command).arg(&file).arg("1").output().unwrap();
                assert!(reply.status.success(), "{ext} {command}: {}", String::from_utf8_lossy(&reply.stderr));
                std::fs::write(output.join(format!("{ext}-{command}.json")), &reply.stdout).unwrap();
                let json: serde_json::Value = serde_json::from_slice(&reply.stdout).unwrap();
                if command == "inspect" {
                    assert_eq!(json["format"], ext);
                    assert_eq!(json["page_count"], layout.total_pages);
                    assert_eq!(json["pages"][0]["table_count"], page.tables.len());
                    assert_eq!(json["pages"][0]["table_cell_count"], page.table_cells.len());
                } else {
                    assert_eq!(json["source_format"], ext);
                    assert_eq!(json["source_page_count"], layout.total_pages);
                    assert_eq!(json["projected_cell_scan_limited"], false);
                }
            }

            state.open_document_path(hwnd, file.clone());
            window.draw_initial_frame().unwrap();
            let tab = state.active_document_tab().unwrap();
            assert_eq!(state.preview.borrow().page().unwrap(), page);
            for row in 0..5 {
                let merged = page.merged_cells.iter().find(|c| c.row == row && c.column == 0).unwrap();
                assert_eq!(merged.table, *many);
                click(table_cell_pointer_for(&window, Some(*many), row, 0, true));
                assert_eq!(state.preview.borrow().selected_merged_cell(), Some(cell(*many, row, 0)));
                let audit = state.preview.borrow().current_cell_audit().unwrap();
                assert_eq!(audit.0.pages, 0..1);
                assert!(!audit.1.limited);
                let label = format!("병합{row}");
                let line = page.text.iter().filter(|run| {
                    (merged.bounds.y..merged.bounds.y + merged.bounds.height).contains(&run.baseline_y)
                        && (merged.bounds.x..merged.bounds.x + merged.bounds.width).contains(&run.bounds.x)
                }).map(|run| run.text.as_str()).collect::<String>();
                assert_eq!(line, label);
            }
            let position = |byte| CellTextPosition { paragraph: cell(*single, 0, 0), byte };
            let start = editor.cell_caret_rect(source, position(0)).unwrap();
            let expected = editor.cell_caret_rect(source, position(text.chars().next().unwrap().len_utf8())).unwrap();
            click(point(start.x, start.y + start.height / 2.0));
            let (_, selection) = state.tsf.borrow().as_ref().unwrap().staging_view();
            assert_eq!(selection, crate::text_store::Selection::caret(0));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, crate::text_store::Selection::caret(1));
            let (visible, _) = state.tsf.borrow().as_ref().unwrap().staging_view();
            assert_eq!(String::from_utf16(&visible).unwrap(), text);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().paragraph,
                DocumentSourceLocation::Cell(position(0).paragraph));
            assert!(state.preview.borrow().selected_merged_cell().is_none());
            assert_eq!(state.preview.borrow().active_caret_at(text.chars().next().unwrap().len_utf8()), Ok(expected));
            command(hwnd, MenuCommand::NewTab);
            assert_ne!(state.active_document_tab(), Some(tab));
            assert!(state.preview.borrow().page().unwrap().table_cells.is_empty());
            assert!(!state.preview.borrow().cell_view_active());
            assert!(state.preview.borrow().selected_merged_cell().is_none());
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, text);
            state.cycle_document_tab(hwnd, false);
            command(hwnd, MenuCommand::CloseTab);
            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(std::fs::read(file).unwrap(), bytes);
            assert!(!state.preview.borrow().has_unsaved_changes());
            println!("{ext}: five merged clicks, one text caret, other tab isolated, CLI read-only");
        }
        assert_eq!(std::fs::read(fixture).unwrap(), template);
    });
}

const PICTURE_BOUNDARY_ROOT: &str = "JUEONY_N015_SYNTHETIC_ROOT";
const RECTANGLE_BOUNDARY_ROOT: &str = "JUEONY_N015_RECTANGLE_ROOT";
const RECTANGLE_BOUNDARY_PROBE: &str = "window::window_tabs_test::root_rectangle_boundary_restart_probe";
const RECTANGLE_BOUNDARY_PREFIX: &str = "jueony-n015-rect-";

#[test]
fn root_rectangle_boundary_keeps_only_live_single_selection() {
    on_worker_desktop("root_rectangle_boundary_keeps_only_live_single_selection", || {
        let scratch = tempfile::Builder::new().prefix(RECTANGLE_BOUNDARY_PREFIX).tempdir().unwrap();
        exercise_root_rectangle_boundary(scratch.path(), false);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", RECTANGLE_BOUNDARY_PROBE, "--nocapture"])
            .env(RECTANGLE_BOUNDARY_ROOT, scratch.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
        eprint!("{stderr}");
    });
}

#[test]
fn root_rectangle_boundary_restart_probe() {
    if std::env::var_os(RECTANGLE_BOUNDARY_ROOT).is_none() { return; }
    on_worker_desktop(RECTANGLE_BOUNDARY_PROBE, || {
        let root = PathBuf::from(std::env::var_os(RECTANGLE_BOUNDARY_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(RECTANGLE_BOUNDARY_PREFIX));
        exercise_root_rectangle_boundary(&root, true);
    });
}

fn exercise_root_rectangle_boundary(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{DocumentFormat, open};
    use jueony_editor_native::workspaces::WorkspaceCommand;
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "루트 사각형 검사" }).unwrap();
    }
    let mut editor = open();
    let original = editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle-disjoint.hwpx")).unwrap();
    let replacement = editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle-overlap.hwpx")).unwrap();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = root.join(format!("root-rectangles.{extension}"));
        let bytes = editor.encode_document(original, format).unwrap();
        if !restarted { std::fs::write(&path, &bytes).unwrap(); }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile.clone());
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        state.open_document_path(hwnd, path.clone());
        assert_eq!(state.preview.borrow().file_path(), Some(path.as_path()));
        let shape = state.preview.borrow().page().unwrap().basic_rectangle.unwrap();
        assert_eq!(state.preview.borrow().selected_rectangle().map(|(active, _)| active.owner),
            restarted.then_some(shape.owner));
        if restarted {
            let dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&dir).unwrap();
            let first = workspaces.state().active_workspace().unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무 검사" }).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert!(state.preview.borrow().selected_rectangle().is_none());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().selected_rectangle().map(|(active, _)| active.owner), Some(shape.owner));
        }
        for control in [false, true] {
            picture_boundary_click(&window, shape.bounds, control);
            assert_eq!(state.preview.borrow().selected_rectangle().map(|(active, _)| active.owner), Some(shape.owner));
            assert_eq!(unsafe { GetFocus() }, hwnd);
        }
        let tab = state.active_document_tab().unwrap();
        command(hwnd, MenuCommand::NewTab);
        assert_ne!(state.active_document_tab(), Some(tab));
        assert!(state.preview.borrow().selected_rectangle().is_none());
        command(hwnd, MenuCommand::CloseTab);
        assert_eq!(state.active_document_tab(), Some(tab));
        assert!(state.preview.borrow().selected_rectangle().is_none());
        picture_boundary_click(&window, shape.bounds, false);
        assert_eq!(state.preview.borrow().selected_rectangle().map(|(active, _)| active.owner), Some(shape.owner));
        assert!(!state.preview.borrow().has_unsaved_changes());
        if restarted {
            let changed = editor.encode_document(replacement, format).unwrap();
            assert_ne!(changed, bytes);
            std::fs::write(&path, &changed).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert!(state.preview.borrow().selected_rectangle().is_none());
            assert_eq!(std::fs::read(&path).unwrap(), changed);
            eprintln!("{format:?}: fresh process restored exact rectangle; click/Ctrl+click, owner, focus and tab order verified; external replacement cleared the last owner");
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        if !restarted { assert_eq!(std::fs::read(&path).unwrap(), bytes); }
    }
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

const PICTURE_BOUNDARY_PROBE: &str = "window::window_tabs_test::picture_boundary_restart_probe";
const PICTURE_BOUNDARY_PREFIX: &str = "jueony-g030-";

fn picture_boundary_bounds(window: &Window) -> [jueony_editor_native::PageRect; 2] {
    let preview = window.state.preview.borrow();
    let [first, second] = preview.page().unwrap().pictures.as_slice() else { panic!("two direct pictures") };
    assert!(first.inline && second.inline);
    assert_ne!(first.owner, second.owner);
    assert_ne!(first.bounds, second.bounds);
    [first.bounds, second.bounds]
}

fn picture_boundary_click(window: &Window, bounds: jueony_editor_native::PageRect, control: bool) {
    let modifiers = if control { MK_CONTROL } else { 0 };
    picture_boundary_click_with_modifiers(window, bounds, modifiers);
}

fn picture_boundary_click_with_modifiers(window: &Window, bounds: jueony_editor_native::PageRect, modifiers: usize) {
    let hwnd = window.hwnd;
    let point = window_table_caption_test::point_for_bounds(window, bounds).0;
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_LBUTTON | modifiers)), Some(point));
        SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(modifiers)), Some(point));
    }
}

#[test]
fn picture_boundary_restarts_only_the_last_explicit_owner() {
    on_worker_desktop("picture_boundary_restarts_only_the_last_explicit_owner", || exercise_picture_boundary(false));
}

#[test]
fn n015_inline_picture_pair_restarts_exact_click_order_in_both_formats() {
    on_worker_desktop("n015_inline_picture_pair_restarts_exact_click_order_in_both_formats", || exercise_picture_boundary(true));
}

fn exercise_picture_boundary(pair: bool) {
        use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, TextPosition};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let root = tempfile::Builder::new().prefix(PICTURE_BOUNDARY_PREFIX).tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 그림 업무" }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "단일 그림 선택 검사" }).unwrap();
        let png = |comment: &str| {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.add_text_chunk("Comment".into(), comment.into()).unwrap();
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[40, 90, 200, 255]).unwrap();
            writer.finish().unwrap();
            bytes
        };
        let original_png = png("synthetic original");
        let mut editor = jueony_editor_native::open();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let second_at = TextPosition { paragraph: Paragraph { index: 1, ..at.paragraph }, byte: 0 };
        let mut seed = |last: &[u8]| {
            let blank = editor.create_document().unwrap();
            let text = editor.paste_body(blank, at, at, "첫 문단\n둘째 문단").unwrap().version;
            let first = editor.insert_inline_png(text, at, PageLength(2400), PageLength(1200), &original_png).unwrap();
            editor.insert_inline_png(first, second_at, PageLength(2400), PageLength(1200), last).unwrap()
        };
        let second = seed(&original_png);
        let replacement = pair.then(|| seed(&png("synthetic replacement")));
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.path().join(format!("pictures.{ext}"));
            let bytes = editor.encode_document(second, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            if let Some(replacement) = replacement {
                let changed = editor.encode_document(replacement, format).unwrap();
                assert_ne!(changed, bytes);
                std::fs::write(root.path().join(format!("changed.{ext}")), &changed).unwrap();
            }
            if format == DocumentFormat::Hwp {
                state.open_document_path(hwnd, path.clone());
            } else {
                assert!(state.create_document_tab(hwnd, Some(path.clone())));
            }
            let [first_bounds, second_bounds] = picture_boundary_bounds(&window);
            if pair {
                let select = || {
                    picture_boundary_click(&window, second_bounds, false);
                    picture_boundary_click_with_modifiers(&window, first_bounds, MK_CONTROL | MK_SHIFT);
                    let preview = state.preview.borrow();
                    assert_eq!(preview.picture_pair_highlights(), Some([second_bounds, first_bounds]));
                    assert_eq!(preview.picture_selection_bounds(), None);
                    assert!(!preview.has_rectangle_focus());
                    assert!(preview.picture_resize_for_edit().is_err());
                };
                select();
                let version = state.preview.borrow().document_version();
                unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('x' as usize)), None); }
                assert_eq!(state.preview.borrow().document_version(), version);
                shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                assert!(state.preview.borrow().picture_pair_owners().is_none());
                select();
                let mut frame = RECT::default();
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut frame).unwrap();
                    TEST_WINDOW_DPI.set(Some((hwnd, 144)));
                    SendMessageW(hwnd, windows::Win32::UI::WindowsAndMessaging::WM_DPICHANGED,
                        Some(WPARAM((144 | (144 << 16)) as usize)), Some(LPARAM(&frame as *const RECT as isize)));
                }
                window.draw_initial_frame().unwrap();
                assert_eq!(state.preview.borrow().picture_pair_highlights(), Some([second_bounds, first_bounds]));
                TEST_WINDOW_DPI.take();
                let restored_dpi = dpi(hwnd);
                unsafe {
                    SendMessageW(hwnd, windows::Win32::UI::WindowsAndMessaging::WM_DPICHANGED,
                        Some(WPARAM((restored_dpi | (restored_dpi << 16)) as usize)), Some(LPARAM(&frame as *const RECT as isize)));
                }
                // Leave the final frame queued and let tab switch/close draw it before saving.
                state.change_view(hwnd, |_, _, _, _| {});
                let preview = state.preview.borrow();
                let owners = preview.picture_pair_owners().unwrap();
                assert!(!preview.has_painted_inline_pictures(&owners), "{format:?} before transition");
            } else {
                // Leave a viewport repaint queued before the first explicit click.
                state.change_view(hwnd, |_, _, _, _| {});
                picture_boundary_click(&window, first_bounds, false);
                assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(first_bounds));
                assert!(!state.preview.borrow().has_unpainted_inline_picture_selection(), "{format:?} first click");
                picture_boundary_click(&window, second_bounds, true);
                assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(second_bounds));
                assert!(!state.preview.borrow().has_unpainted_inline_picture_selection(), "{format:?} last click");
            }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        drop(window);
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.env_remove("JUEONY_N015_PICTURE_PAIR");
        if pair { child.env("JUEONY_N015_PICTURE_PAIR", "1"); }
        let result = child
            .args(["--exact", PICTURE_BOUNDARY_PROBE, "--nocapture"])
            .env(PICTURE_BOUNDARY_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
        eprint!("{}", String::from_utf8_lossy(&result.stderr));
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

#[test]
fn picture_boundary_restart_probe() {
    if std::env::var_os(PICTURE_BOUNDARY_ROOT).is_none() { return; }
    on_worker_desktop(PICTURE_BOUNDARY_PROBE, || {
        use jueony_editor_native::{DocumentFormat, PageLength};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let root = PathBuf::from(std::env::var_os(PICTURE_BOUNDARY_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(PICTURE_BOUNDARY_PREFIX));
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        let owning_workspace = workspaces.state().active_workspace().unwrap();
        let other_workspace = workspaces.state().workspaces().iter().find(|workspace| workspace.id() != owning_workspace).unwrap().id();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mut editor = jueony_editor_native::open();
        let pair = std::env::var_os("JUEONY_N015_PICTURE_PAIR").is_some();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.join(format!("pictures.{ext}"));
            let bytes = std::fs::read(&path).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().file_path(), Some(path.as_path()));
            let [first, last] = picture_boundary_bounds(&window);
            let (original_owners, original_assets) = {
                let preview = state.preview.borrow();
                let [first, last] = preview.page().unwrap().pictures.as_slice() else { panic!("two direct pictures") };
                assert_eq!(first.png, last.png);
                ([first.owner.unwrap(), last.owner.unwrap()], [first.png.clone(), last.png.clone()])
            };
            let expect_selection = |selected| {
                let preview = state.preview.borrow();
                assert_eq!(preview.picture_pair_highlights(), (pair && selected).then_some([last, first]), "{format:?} restart");
                assert_eq!(preview.picture_selection_bounds(), (!pair && selected).then_some(last), "{format:?} restart");
                assert!(!preview.has_rectangle_focus());
            };
            expect_selection(true);

            let sibling = root.join(format!("other.{ext}"));
            std::fs::write(&sibling, &bytes).unwrap();
            let original_tab = state.active_document_tab().unwrap();
            assert!(state.create_document_tab(hwnd, Some(sibling.clone())));
            assert_ne!(state.active_document_tab(), Some(original_tab));
            assert_eq!(picture_boundary_bounds(&window)[1], last);
            expect_selection(false);
            shortcut(state, hwnd, VK_TAB.0, true, false);
            assert_eq!(state.active_document_tab(), Some(original_tab));
            expect_selection(true);
            assert_eq!(unsafe { GetFocus() }, hwnd);
            shortcut(state, hwnd, VK_TAB.0, true, false);
            command(hwnd, MenuCommand::CloseTab);
            assert_eq!(state.active_document_tab(), Some(original_tab));
            expect_selection(true);
            assert_eq!(std::fs::read(&sibling).unwrap(), bytes);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);

            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert_eq!(picture_boundary_bounds(&window)[1], last);
            expect_selection(false);
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: owning_workspace }).unwrap();
            state.open_document_path(hwnd, path.clone());
            expect_selection(true);

            let changed = if pair {
                std::fs::read(root.join(format!("changed.{ext}"))).unwrap()
            } else {
                let original = editor.open_document(&bytes).unwrap();
                let other_owner = state.preview.borrow().page().unwrap().pictures[0].owner.unwrap();
                let modified = editor.resize_inline_png(original, other_owner, (PageLength(3600), PageLength(1200))).unwrap();
                editor.encode_document(modified, format).unwrap()
            };
            std::fs::write(&path, &changed).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert_eq!(picture_boundary_bounds(&window)[1], last);
            if pair {
                assert_eq!(picture_boundary_bounds(&window), [first, last]);
                let preview = state.preview.borrow();
                let [first, last] = preview.page().unwrap().pictures.as_slice() else { panic!("two direct pictures") };
                assert_eq!([first.owner.unwrap(), last.owner.unwrap()], original_owners);
                assert_eq!(first.png, original_assets[0]);
                assert_ne!(last.png, original_assets[1]);
                let pixels = |bytes: &[u8]| {
                    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
                    let mut data = vec![0; reader.output_buffer_size().unwrap()];
                    let frame = reader.next_frame(&mut data).unwrap();
                    assert_eq!(frame.color_type, png::ColorType::Rgba);
                    assert_eq!(frame.bit_depth, png::BitDepth::Eight);
                    data.truncate(frame.buffer_size());
                    (frame.width, frame.height, data)
                };
                assert_eq!(pixels(&last.png), pixels(&original_assets[1]));
            }
            expect_selection(false);
            assert_eq!(std::fs::read(path).unwrap(), changed);
            eprintln!("{format:?}: restart restored the requested picture selection; Ctrl+Tab retained focus; sibling, foreign workspace and replacement had no selection");
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn g105_captioned_overlap_shell_save_keeps_origins_and_one_undo() {
    on_worker_desktop("g105_captioned_overlap_shell_save_keeps_origins_and_one_undo", || {
        check_captioned_overlap_shell_save(false);
    });
}

#[test]
#[ignore = "requires N001_MATRIX_DIR from the pinned overlap_tail_storage regression"]
fn n001_captioned_overlap_shell_save_both_formats() {
    on_ignored_worker_desktop("n001_captioned_overlap_shell_save_both_formats", || {
        check_captioned_overlap_shell_save(true);
    });
}

fn check_captioned_overlap_shell_save(matrix: bool) {
    use crate::file_dialog::modal_test::FORM_SAVE_REQUEST;
    use jueony_editor_native::{BodyObjectAddress, BodyObjectStory, DocumentError, Paragraph, TextPosition};
    use sha2::{Digest, Sha256};
    use std::{fs, os::windows::io::{AsRawHandle, RawHandle}};

    {
        #[repr(C)]
        #[derive(Debug, Default, Eq, PartialEq)]
        struct FileId { volume: u64, id: [u8; 16] }
        windows::core::link!("kernel32.dll" "system" fn GetFileInformationByHandleEx(
            file: RawHandle, class: i32, info: *mut FileId, size: u32,
        ) -> windows::core::BOOL);
        let identity = |path: &std::path::Path| {
            let file = fs::File::open(path).unwrap();
            let mut id = FileId::default();
            assert!(unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), 18, &mut id, size_of::<FileId>() as u32) }.as_bool());
            id
        };
        let tail = Paragraph { section: 0, index: 3 };
        let caption = BodyObjectAddress { anchor: Paragraph { section: 0, index: 2 }, control: 0 };
        let geometry = |editor: &jueony_editor_native::Jueony, version| {
            let text = editor.paragraph(version, tail).unwrap();
            let mut rows: Vec<(usize, usize, u32, f64)> = Vec::new();
            for (scalar, (byte, _)) in text.char_indices().enumerate() {
                let caret = editor.caret_rect(version, TextPosition { paragraph: tail, byte }).unwrap();
                if rows.last().is_none_or(|&(_, _, page, y)| page != caret.page_index || (y - caret.y).abs() > 0.2) {
                    rows.push((scalar, text[..byte].encode_utf16().count(), caret.page_index, caret.y));
                }
            }
            assert_eq!(rows.len(), 7);
            assert_eq!(editor.body_object_text(version, caption, BodyObjectStory::Caption, 0), Ok("표  "));
            let layout = editor.page_layout(version, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            let page = &layout.pages[0];
            assert_eq!(page.tables.len(), 2);
            (rows, page.tables.clone())
        };
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let cases = if matrix {
            let corpus = PathBuf::from(std::env::var_os("N001_MATRIX_DIR").unwrap());
            vec![
                ("below", "hwp", fs::read(corpus.join("below.hwp")).unwrap(), 247.33,
                    "4cbbf05b59f363fdd39671c1bdbc6ffb3dd78bd435abebdc32406c5f52e5109e"),
                ("below", "hwpx", fs::read(corpus.join("below.hwpx")).unwrap(), 255.33,
                    "d5ddd59242e2e8e507dafe374449281fbb80d04ea601f06235f31a4f02f42357"),
                ("above", "hwp", fs::read(corpus.join("above.hwp")).unwrap(), 272.00,
                    "9e39c43c37f30a39d99403910b650ff9b1822e97b5cb5abc55476ff63589397e"),
                ("above", "hwpx", fs::read(corpus.join("above.hwpx")).unwrap(), 280.00,
                    "d297a95e68a0ecd538fefce518b611c9a0c14de0689149081620677f33b9af9f"),
                ("right", "hwp", fs::read(corpus.join("right.hwp")).unwrap(), 247.33,
                    "38f23c040f29328fffbed3120c05d0b66144e5f03d4d5ff492dc7da5a19a1032"),
                ("right", "hwpx", fs::read(corpus.join("right.hwpx")).unwrap(), 255.33,
                    "e771686c29c1d00c7fed7869fbda3a85045a9d9c15e8a2e26b2454419d29ddec"),
            ]
        } else { vec![
            ("plus", "hwp", include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g105-g106-caption-positive.hwp").to_vec(),
                247.33, "4cbbf05b59f363fdd39671c1bdbc6ffb3dd78bd435abebdc32406c5f52e5109e"),
            ("minus", "hwp", include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g105-g106-caption-negative.hwp").to_vec(),
                238.23, "fdd33ba0d1ac730cc14bf538533ea15b102efa58dff9b54371818d3d69371835"),
        ] };
        for (name, extension, bytes, table_y, saved_hash) in cases {
            let source = scratch.path().join(format!("{name}-source.{extension}"));
            let target = scratch.path().join(format!("{name}-saved.{extension}"));
            fs::write(&source, &bytes).unwrap();
            let source_id = identity(&source);
            let mut reader = jueony_editor_native::open();
            let opened = reader.open_file(source.clone()).unwrap();
            let expected = geometry(&reader, opened);
            assert!((expected.1[1].y - table_y).abs() < 0.2, "{name}: {:?}", expected.1);
            state.open_document_path(hwnd, source.clone());
            {
                let mut preview = state.preview.borrow_mut();
                assert!(preview.replace_search_match("앞", "가").is_some());
                preview.replace_search_match("앞", "가");
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "가 본문");
            }
            let dirty = state.preview.borrow().dirty_version().unwrap();
            let edited = state.preview.borrow().page().unwrap().clone();
            FORM_SAVE_REQUEST.set(Some((target.clone(), true)));
            command(hwnd, MenuCommand::SaveAs);
            assert!(!target.exists());
            assert_eq!(state.preview.borrow().dirty_version(), Some(dirty));
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(identity(&source), source_id);
            assert_eq!(fs::read(&source).unwrap(), bytes);
            FORM_SAVE_REQUEST.set(Some((target.clone(), false)));
            command(hwnd, MenuCommand::SaveAs);
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert_eq!(state.preview.borrow().file_path(), Some(target.as_path()));
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(format!("{:x}", Sha256::digest(fs::read(&target).unwrap())), saved_hash);
            let saved = reader.open_file(target.clone()).unwrap();
            assert_eq!(&reader.page_layout(saved, 0..1).unwrap().pages[0], &edited);
            assert_eq!(geometry(&reader, saved), expected);
            println!("{name}.{extension}: Shell cancel and approval, caret row starts {:?}, saved {saved_hash}",
                expected.0.iter().map(|line| line.1).collect::<Vec<_>>());
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "앞 본문");
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
            command(hwnd, MenuCommand::Save);
            if extension == "hwp" {
                assert_eq!(fs::read(&target).unwrap(), bytes);
            }
            let undone = reader.open_file(target.clone()).unwrap();
            assert_eq!(reader.paragraph(undone, Paragraph { section: 0, index: 0 }), Ok("앞 본문"));
            assert_eq!(geometry(&reader, undone), expected);
            assert_eq!(identity(&source), source_id);
            assert_eq!(fs::read(&source).unwrap(), bytes);
            assert_eq!(reader.undo(undone), Err(DocumentError::HistoryUnavailable));

            if !matrix {
                command(hwnd, MenuCommand::Redo);
                assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "가 본문");
                command(hwnd, MenuCommand::Save);
                assert_eq!(state.preview.borrow().file_path(), Some(target.as_path()));
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(format!("{:x}", Sha256::digest(fs::read(&target).unwrap())), saved_hash);
                let redone = reader.open_file(target).unwrap();
                assert_eq!(reader.paragraph(redone, Paragraph { section: 0, index: 0 }), Ok("가 본문"));
                assert_eq!(&reader.page_layout(redone, 0..1).unwrap().pages[0], &edited);
                assert_eq!(geometry(&reader, redone), expected);
                assert_eq!(identity(&source), source_id);
                assert_eq!(fs::read(source).unwrap(), bytes);
            }
        }
    }
}

#[test]
#[ignore = "requires the controlled G097_SYNTHETIC_HWP overlap fixture"]
fn g097_hwp_overlap_save_failures_preserve_files_and_live_history() {
    on_test_desktop("G097OverlapSave", |_| {
        use jueony_editor_native::{FileError, Paragraph, TextPosition};
        use sha2::{Digest, Sha256};
        use std::fs::{self, File, OpenOptions};
        use std::os::windows::{io::{AsRawHandle, RawHandle}, fs::OpenOptionsExt};

        #[repr(C)]
        #[derive(Debug, Default, PartialEq, Eq)]
        struct FileId { volume: u64, id: [u8; 16] }
        windows::core::link!("kernel32.dll" "system" fn GetFileInformationByHandleEx(
            file: RawHandle, class: i32, info: *mut FileId, size: u32,
        ) -> windows::core::BOOL);
        let file_id = |path: &std::path::Path| {
            let file = File::open(path).unwrap();
            let mut identity = FileId::default();
            assert!(unsafe { GetFileInformationByHandleEx(
                file.as_raw_handle(), 18, &mut identity, size_of::<FileId>() as u32,
            ) }.as_bool());
            identity
        };

        let fixture = PathBuf::from(std::env::var_os("G097_SYNTHETIC_HWP").unwrap());
        let bytes = fs::read(&fixture).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)),
            "7efc35816157338223ac3a7e2a0df61a572e56a55affbf47f3010f845e6ab524");
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("원본.hwp");
        let occupied = scratch.path().join("기존.hwp");
        let archived = scratch.path().join("이전 원본.hwp");
        let copy = scratch.path().join("새 사본.hwp");
        fs::write(&source, &bytes).unwrap();
        fs::write(&occupied, &bytes).unwrap();
        let identity = file_id(&source);
        let occupied_id = file_id(&occupied);
        let entries = || {
            let mut entries: Vec<_> = fs::read_dir(scratch.path()).unwrap()
                .map(|item| item.unwrap().file_name()).collect();
            entries.sort();
            entries
        };
        let clean_entries = entries();

        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        state.open_document_path(hwnd, source.clone());
        let tab = state.active_document_tab().unwrap();
        let tail = TextPosition { paragraph: Paragraph { section: 0, index: 3 }, byte: 0 };
        state.preview.borrow_mut().return_from_story(tail);
        state.sync_active_tsf(&mut state.preview.borrow_mut());
        let current = || {
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            (snapshot.version, snapshot.caret, snapshot.anchor, snapshot.text.to_owned())
        };
        let original = current().3;
        let page_geometry = |page: &jueony_editor_native::DocumentPage| {
            (page.index, page.tables.clone(), page.table_cells.iter().map(|cell| (cell.table, cell.bounds)).collect::<Vec<_>>())
        };
        let layout = || page_geometry(state.preview.borrow().page().unwrap());
        let original_layout = layout();
        assert_eq!(original_layout.1.len(), 2);
        write_text(hwnd, "검");
        let edited = current();
        assert_eq!(edited.3, format!("검{original}"));
        assert_eq!(layout(), original_layout);
        let assert_live = || {
            assert_eq!(current(), edited);
            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
            assert_eq!(state.preview.borrow().dirty_version(), Some(edited.0));
            assert_eq!(layout(), original_layout);
        };

        // Readback can still open the source; replacement cannot acquire delete sharing.
        let lock = OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
        let result = state.document_file_session().save(None);
        assert!(matches!(result, Err(FileError::PermissionDenied | FileError::WriteFailed)));
        if let Err(error) = result { eprintln!("regular save with replacement blocked: {error:?}"); }
        assert_eq!(file_id(&source), identity);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert_eq!(entries(), clean_entries);
        assert_live();
        drop(lock);

        assert!(matches!(state.document_file_session().save(Some(source.clone())), Err(FileError::TargetExists)));
        assert!(matches!(state.document_file_session().save(Some(occupied.clone())), Err(FileError::TargetExists)));
        let absent = scratch.path().join("없는 폴더").join("실패.hwp");
        let result = state.document_file_session().save(Some(absent.clone()));
        assert!(matches!(result, Err(FileError::NotFound)));
        assert!(!absent.exists());
        assert_eq!(file_id(&source), identity);
        assert_eq!(file_id(&occupied), occupied_id);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert_eq!(fs::read(&occupied).unwrap(), bytes);
        assert_eq!(entries(), clean_entries);
        assert_live();

        fs::rename(&source, &archived).unwrap();
        fs::copy(&archived, &source).unwrap();
        let replacement = file_id(&source);
        let conflicting_entries = entries();
        assert_ne!(replacement, identity);
        assert!(matches!(state.document_file_session().save(None), Err(FileError::ExternalChange)));
        assert!(matches!(state.document_file_session().save(Some(source.clone())), Err(FileError::TargetExists)));
        assert_eq!(entries(), conflicting_entries);
        assert_eq!(file_id(&archived), identity);
        assert_eq!(file_id(&source), replacement);
        assert_eq!(fs::read(&archived).unwrap(), bytes);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert_live();

        command(hwnd, MenuCommand::Undo);
        assert_eq!(current().3, original);
        command(hwnd, MenuCommand::Redo);
        assert_eq!(current().3, edited.3);
        assert!(matches!(state.document_file_session().save(Some(copy.clone())), Ok(FileSaveOutcome::Written)));
        assert_eq!(state.preview.borrow().file_path(), Some(copy.as_path()));
        assert!(!state.preview.borrow().has_unsaved_changes());
        assert_eq!(state.active_document_tab(), Some(tab));
        let mut readback = jueony_editor_native::open();
        let saved = readback.open_file(copy.clone()).unwrap();
        assert_eq!(readback.paragraph(saved, tail.paragraph).unwrap(), edited.3);
        let pages = readback.page_layout(saved, 0..1).unwrap();
        assert_eq!(page_geometry(&pages.pages[0]), original_layout);
        let saved_id = file_id(&copy);
        command(hwnd, MenuCommand::Undo);
        assert_eq!(current().3, original);
        assert!(state.preview.borrow().has_unsaved_changes());
        assert!(matches!(state.document_file_session().save(None), Ok(FileSaveOutcome::Written)));
        assert_ne!(file_id(&copy), saved_id);
        assert!(!state.preview.borrow().has_unsaved_changes());
        state.open_document_path(hwnd, copy);
        assert_eq!(layout(), original_layout);
        assert_eq!(file_id(&source), replacement);
        assert_eq!(file_id(&archived), identity);
        assert_eq!(fs::read(archived).unwrap(), bytes);
        assert_eq!(fs::read(source).unwrap(), bytes);
        assert_eq!(fs::read(occupied).unwrap(), bytes);
        assert_eq!(entries().len(), conflicting_entries.len() + 1);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_local_read_loop_uses_the_approved_active_document() {
    #[path = "read_loop_wire_test_adapter.rs"]
    mod wire;
    use jueony_editor_native::{
        DocumentError, DocumentFormat, Paragraph, TextPosition,
        document_context::ContextError,
        document_read_loop::{Observation, PlannerFailure, Progress, ReadAction, ReadLoopError},
    };
    use std::sync::atomic::AtomicBool;

    on_test_desktop("LocalReadLoop", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut author = jueony_editor_native::open();
        let blank = author.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: first, byte: 0 };
        let label = "승인🧩";
        let paragraphs = format!("{label}{}{}", "x".repeat(4000), "\n숨김".repeat(40));
        let version = author.paste_body(blank, at, at, &paragraphs).unwrap().version;
        let list = ReadAction::List { section: 0, offset: 0 };
        let read = |start, count| ReadAction::Read { paragraph: first, start, count };
        let cancelled = AtomicBool::new(false);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let file = scratch.path().join(format!("approved.{ext}"));
            let original = author.encode_document(version, format).unwrap();
            std::fs::write(&file, &original).unwrap();
            state.open_document_path(hwnd, file.clone());
            window.draw_initial_frame().unwrap();
            let before = state.preview.borrow().text_snapshot().unwrap().version;
            assert!(state.preview.borrow().approved_test_read_loop(|_| false).is_none());
            let approve = || state.preview.borrow().approved_test_read_loop(|version| version == before).unwrap();

            let mut run = approve();
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |obs| {
                assert_eq!(*obs, Observation::Start);
                Ok(list)
            }), Ok(Progress::AwaitingAction));
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |obs| {
                let Observation::Listed(page) = obs else { panic!("expected address list") };
                assert_eq!(page.paragraphs.len(), 40);
                assert_eq!(page.paragraphs[0], first);
                assert_eq!(page.next_offset, Some(40));
                Err(PlannerFailure::TemporarilyUnavailable)
            }), Ok(Progress::RetryPending));
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |obs| {
                assert!(matches!(obs, Observation::Listed(_)));
                Ok(read(0, 3))
            }), Ok(Progress::AwaitingAction));
            let mut shown = String::new();
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |obs| {
                let Observation::Read { paragraph, text, characters, .. } = obs else { panic!("expected read") };
                assert_eq!((*paragraph, characters.clone()), (first, 0..3));
                assert_eq!(text, label);
                shown.clone_from(text);
                Ok(ReadAction::Confirm)
            }), Ok(Progress::Confirmed));
            state.set_notice(hwnd, format!("문단 주소 40개 · 읽기 결과 {shown}"));
            window.draw_initial_frame().unwrap();

            let mut run = approve();
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Err(PlannerFailure::TemporarilyUnavailable)), Ok(Progress::RetryPending));
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Err(PlannerFailure::TemporarilyUnavailable)), Err(ReadLoopError::RetryLimit));

            let mut run = approve();
            state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Ok(list)).unwrap();
            state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Ok(read(0, 4000))).unwrap();
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Ok(read(3999, 2))),
                Err(ReadLoopError::Context(ContextError::BudgetExceeded)));

            let mut run = approve();
            state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Ok(list)).unwrap();
            for offset in 0..7 {
                state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Ok(read(offset, 1))).unwrap();
            }
            assert_eq!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| Ok(read(7, 1))),
                Err(ReadLoopError::CallLimit));

            for _ in 0..3 {
                state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, true);
            }
            wire::verify_consent_ui(hwnd, &state.preview);
            wire::verify_selection_command(hwnd, || command(hwnd, MenuCommand::ReadSelection));
            let (selection_review, _) = state.preview.borrow().review_local_selection_read().unwrap();
            state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, true);
            assert!(state.preview.borrow().finish_local_selection_read(selection_review.respond(true).unwrap()).is_none());
            state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, true);
            let (tab_review, _) = state.preview.borrow().review_local_selection_read().unwrap();
            let mut wire = wire::verify(&state.preview.borrow(), before, first);
            let mut run = approve();
            command(hwnd, MenuCommand::NewTab);
            assert!(state.preview.borrow().finish_local_selection_read(tab_review.respond(true).unwrap()).is_none());
            assert!(matches!(wire.step(&state.preview.borrow(), &cancelled, |_| panic!("stale wire request")),
                Err(ReadLoopError::Context(ContextError::WrongEditor))));
            assert!(matches!(state.preview.borrow().step_test_read_loop(&mut run, &cancelled, |_| panic!("wrong tab delivered an observation")),
                Err(ReadLoopError::Context(ContextError::WrongEditor))));
            command(hwnd, MenuCommand::CloseTab);
            let mut view = state.preview.borrow_mut();
            assert_eq!(view.text_snapshot().unwrap().version, before);
            assert!(!view.has_unsaved_changes());
            assert_eq!(view.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(file).unwrap(), original);
            println!("{ext}: scoped local JSON, strict replies, cancel/retry limits, wrong tab and unchanged source/history");
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_page_agent_approval_rejects_other_tab_during_review() {
    use jueony_editor_native::{DocumentError, DocumentFormat, ReplaceText, TextRange, open};
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GW_OWNER, GetWindow, IDOK, SetTimer, WM_QUIT};

    unsafe extern "system" fn switch_and_accept(hwnd: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(hwnd, GW_ENABLEDPOPUP) }) else { return };
        if dialog == hwnd || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(hwnd) {
            return;
        }
        let _ = unsafe { KillTimer(Some(hwnd), timer) };
        let tab = strip(hwnd);
        let mut bounds = RECT::default();
        if unsafe { SendMessageW(tab, TCM_GETITEMRECT, Some(WPARAM(1)),
            Some(LPARAM(std::ptr::from_mut(&mut bounds).expose_provenance() as isize))) }.0 != 0
        {
            let point = LPARAM((((bounds.top + bounds.bottom) / 2) << 16
                | ((bounds.left + bounds.right) / 2)) as isize);
            unsafe {
                SendMessageW(tab, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(tab, WM_LBUTTONUP, None, Some(point));
            }
        }
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
    }

    {
        // The standalone libtest process owns this desktop until exit.
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        configure_dpi().unwrap();
        let name = format!("Jueony-PageAgentApprovalTabs-{}", std::process::id())
            .encode_utf16().chain([0]).collect::<Vec<_>>();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null()) };
        assert!(!desktop.is_invalid());
        assert!(unsafe { SetThreadDesktop(desktop) }.as_bool());
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            let scratch = tempfile::tempdir().unwrap();
            let mut author = open();
            let blank = author.create_document().unwrap();
            let seeded = author.replace_text(ReplaceText {
                version: blank,
                range: TextRange { paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "두 탭에 같은 본문",
            }).unwrap();
            let seeded = author.set_section_solid_background(seeded, 0, Some([210, 220, 230])).unwrap();
            let seeded = author.set_section_master_line(seeded, 0, Some("두 탭에 같은 바탕쪽")).unwrap();
            let original = author.encode_document(seeded, format).unwrap();
            let first = scratch.path().join(format!("first.{ext}"));
            let second = scratch.path().join(format!("second.{ext}"));
            std::fs::write(&first, &original).unwrap();
            std::fs::write(&second, &original).unwrap();
            state.open_document_path(hwnd, first.clone());
            let first_tab = state.active_document_tab().unwrap();
            assert!(state.create_document_tab(hwnd, Some(second.clone())));
            let second_tab = state.active_document_tab().unwrap();
            let snapshot = || {
                let preview = state.preview.borrow();
                (preview.page_with_version().unwrap().0, preview.serialize_for_page_approval_test(format))
            };
            let second_before = snapshot();
            shortcut(state, hwnd, VK_TAB.0, true, false);
            assert_eq!(state.active_document_tab(), Some(first_tab));
            let first_before = snapshot();
            assert_eq!(first_before.1, second_before.1);

            for action in ["color", "set", "delete"] {
                assert_eq!(state.active_document_tab(), Some(first_tab));
                if action == "color" {
                    let proposal = state.preview.borrow().review_agent_solid_background([230, 220, 210]).unwrap();
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 229, 25, Some(switch_and_accept)) }, 0);
                    let accepted = crate::model_dialog::confirm_background_macro(hwnd, proposal.review()).unwrap();
                    assert!(accepted);
                    assert_eq!(state.active_document_tab(), Some(second_tab));
                    assert!(state.preview.borrow_mut().apply_agent_solid_background(proposal.respond(accepted).unwrap()).is_err());
                } else {
                    let proposal = if action == "set" {
                        state.preview.borrow().review_agent_master_line("새 바탕쪽".into()).unwrap()
                    } else {
                        state.preview.borrow().review_agent_master_line_deletion().unwrap()
                    };
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 229, 25, Some(switch_and_accept)) }, 0);
                    let accepted = crate::model_dialog::confirm_agent_master_line(hwnd, proposal.comparison()).unwrap();
                    assert!(accepted);
                    assert_eq!(state.active_document_tab(), Some(second_tab));
                    assert_eq!(state.preview.borrow_mut().apply_agent_master_line(proposal.respond(accepted).unwrap()),
                        Err(DocumentError::StaleVersion));
                }
                assert_eq!(snapshot(), second_before);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                shortcut(state, hwnd, VK_TAB.0, true, false);
                assert_eq!(state.active_document_tab(), Some(first_tab));
                assert_eq!(snapshot(), first_before);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
            }
            assert_eq!(std::fs::read(first).unwrap(), original);
            assert_eq!(std::fs::read(second).unwrap(), original);
            println!("A044–A046 {ext}: clicked another live tab inside each open approval; both versions, encoded bytes and Undo preserved");
            drop(window);
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool() {}
        }
    }
}

thread_local! {
    pub(super) static N014_UNCHANGED_SAVE_COUNT: Cell<usize> = const { Cell::new(0) };
}

#[test]
#[ignore = "requires the 17 synthetic fixtures and an isolated Windows desktop"]
fn n014_nested_group_click_highlights_only_verified_path_in_both_formats() {
    on_ignored_worker_desktop("n014_nested_group_click_highlights_only_verified_path_in_both_formats", || {
        let fixtures = PathBuf::from(std::env::var_os("JUEONY_N014_NESTED_FIXTURE_DIR").unwrap());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();

        for extension in ["hwp", "hwpx"] {
            for (stem, child) in [("nested-0", Some(0)), ("nested-1", Some(1)),
                ("nested-overlap", None), ("nested-deeper", None)]
            {
                let name = format!("{stem}.{extension}");
                let path = scratch.path().join(&name);
                let bytes = std::fs::read(fixtures.join(&name)).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                invalidate(hwnd);
                let _ = unsafe { UpdateWindow(hwnd) };
                let (version, ink, expected) = {
                    let preview = state.preview.borrow();
                    assert_eq!(preview.file_path(), Some(path.as_path()));
                    let page = preview.page().unwrap();
                    let ink = page.text.iter().find(|run| run.text.contains("그룹🙂 표시"))
                        .expect("visible nested fixture run").bounds;
                    let x = ink.x + ink.width / 2.0;
                    let y = ink.y + ink.height / 2.0;
                    assert!(preview.direct_group_text_hit(x, y).is_none());
                    let expected = preview.nested_group_text_hit(x, y);
                    assert_eq!(expected.as_ref().map(|hit| hit.children), child.map(|outer| [outer, 0]), "{name}");
                    if let Some(hit) = expected.as_ref() {
                        assert_eq!(hit.bounds, ink);
                        assert_eq!(hit.utf16, 0..7);
                    }
                    (preview.document_version(), ink, expected)
                };
                picture_boundary_click(&window, ink, false);
                let _ = unsafe { UpdateWindow(hwnd) };
                if let Some(hit) = expected {
                    assert!(matches!(state.group_text_highlight.borrow().as_ref().map(|s| &s.hit),
                        Some(GroupTextHit::Nested(current)) if current == &hit));
                    assert!(state.story_writes_suspended.get());
                    let focus = state.preview.borrow();
                    assert!(focus.visible_selected_text_box().is_none());
                    assert!(focus.selected_text_box_for_edit().is_err());
                    drop(focus);
                    assert_eq!(state.selected_nested_group_text_box_view(hwnd, &state.preview.borrow()).as_deref(),
                        Some("그룹🙂 표시"));
                    assert!(state.selected_group_text_box_view(hwnd, &state.preview.borrow()).is_none());
                    assert!(edit_menu_enabled(hwnd, MenuCommand::ViewTextBoxParagraphs));
                    let observed = crate::window::window_footnote_test::exercise_story_modal_selection(
                        &window, MenuCommand::ViewTextBoxParagraphs, Some((4, 1)), true,
                    );
                    assert_eq!(observed, (4, 1));
                    assert!(state.group_text_highlight.borrow().is_none());
                    assert!(!state.story_writes_suspended.get());
                    window.draw_initial_frame().unwrap();
                    picture_boundary_click(&window, ink, false);
                    let _ = unsafe { UpdateWindow(hwnd) };
                    assert!(state.group_text_highlight.borrow().is_some());
                    assert_eq!(crate::window::window_footnote_test::exercise_story_modal_selection(
                        &window, MenuCommand::ViewTextBoxParagraphs, None, false,
                    ), (0, 0));
                    window.draw_initial_frame().unwrap();
                    picture_boundary_click(&window, ink, false);
                    assert!(state.group_text_highlight.borrow().is_some());
                    let original = state.preview.borrow().verified_view_source().unwrap();
                    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
                    let saves = N014_UNCHANGED_SAVE_COUNT.get();
                    unsafe {
                        SendMessageW(hwnd, WM_CHAR, Some(WPARAM(88)), Some(LPARAM(1)));
                        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ModelSimpleCellTextWithExcel as usize)), Some(LPARAM(0)));
                    }
                    assert!(!state.model_session.has_request());
                    assert!(!state.model_session.has_review());
                    assert_eq!(state.preview.borrow().document_version(), version);
                    assert!(state.group_text_highlight.borrow().is_some());
                    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), Some(LPARAM(0))); }
                    assert_eq!(N014_UNCHANGED_SAVE_COUNT.get(), saves + 1);
                    assert!(state.group_text_highlight.borrow().is_none());
                    assert!(!state.story_writes_suspended.get());
                    assert_eq!(state.preview.borrow().verified_view_source().unwrap(), original);
                    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), modified);
                } else {
                    assert!(state.group_text_highlight.borrow().is_none(), "{name}");
                }
                assert_eq!(state.preview.borrow().document_version(), version);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
#[ignore = "requires the 04 synthetic fixtures and an isolated Windows desktop"]
fn n014_group_child_click_highlights_current_frame_in_both_formats() {
    on_ignored_worker_desktop("n014_group_child_click_highlights_current_frame_in_both_formats", || {
        let fixtures = std::path::PathBuf::from(std::env::var_os("JUEONY_N014_FIXTURE_DIR")
            .expect("04 synthetic N014 fixtures"));
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for extension in ["hwp", "hwpx"] {
            for child in [0, 1] {
                let name = format!("n014-group-child-{child}.{extension}");
                let path = scratch.path().join(&name);
                let bytes = std::fs::read(fixtures.join(name)).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                invalidate(hwnd);
                let _ = unsafe { UpdateWindow(hwnd) };
                let (group, direct, version) = {
                    let preview = state.preview.borrow();
                    let page = preview.page().unwrap();
                    let hit = page.text.iter().find_map(|run| {
                        let b = run.bounds;
                        preview.direct_group_text_hit(b.x + b.width / 2.0, b.y + b.height / 2.0)
                    }).expect("group run");
                    assert_eq!(hit.child, child);
                    (hit, page.text_boxes[0].bounds, preview.document_version())
                };
                picture_boundary_click(&window, group.bounds, false);
                let _ = unsafe { UpdateWindow(hwnd) };
                assert!(matches!(state.group_text_highlight.borrow().as_ref().map(|s| &s.hit),
                    Some(GroupTextHit::Direct(hit)) if hit == &group));
                assert!(state.preview.borrow().visible_selected_text_box().is_none());
                assert!(state.rectangle_caret.get().is_none());
                assert!(state.story_writes_suspended.get());
                unsafe {
                    SendMessageW(hwnd, WM_CHAR, Some(WPARAM(u16::from(b'X').into())), Some(LPARAM(1)));
                    SendMessageW(hwnd, WM_COMMAND,
                        Some(WPARAM(MenuCommand::ModelSimpleCellTextWithExcel as usize)), Some(LPARAM(0)));
                }
                assert_eq!(state.preview.borrow().document_version(), version);
                assert!(!state.model_session.has_request());
                assert!(!state.model_session.has_review());
                let painted = state.group_paint_frame.get().expect("successful group paint");
                state.view.set(View::from_preference(ViewPreferences::FitWidth));
                assert!(state.group_hit_in_painted_frame(hwnd, &state.preview.borrow(),
                    group.bounds.x + group.bounds.width / 2.0, group.bounds.y + group.bounds.height / 2.0).is_none());
                state.view.set(painted.view);
                let mut old = painted;
                old.version.revision = old.version.revision.wrapping_add(1);
                state.group_paint_frame.set(Some(old));
                assert!(state.group_hit_in_painted_frame(hwnd, &state.preview.borrow(),
                    group.bounds.x + group.bounds.width / 2.0, group.bounds.y + group.bounds.height / 2.0).is_none());
                state.group_paint_frame.set(Some(painted));
                let mut current = state.group_text_highlight.borrow_mut();
                let GroupTextHit::Direct(hit) = &mut current.as_mut().unwrap().hit else { panic!("direct hit"); };
                hit.bounds.width += 1.0;
                drop(current);
                invalidate(hwnd);
                let _ = unsafe { UpdateWindow(hwnd) };
                assert!(state.group_text_highlight.borrow().is_none());
                picture_boundary_click(&window, direct, false);
                assert!(state.group_text_highlight.borrow().is_none());
                assert!(state.preview.borrow().visible_selected_text_box().is_some());
                assert_eq!(state.preview.borrow().document_version(), version);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                invalidate(hwnd);
                let _ = unsafe { UpdateWindow(hwnd) };
                let tab = state.active_document_tab().unwrap();
                let menu = |command: MenuCommand| unsafe {
                    SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)));
                };
                picture_boundary_click(&window, group.bounds, false);
                assert!(state.group_text_highlight.borrow().is_some());
                menu(MenuCommand::NewTab);
                assert_ne!(state.active_document_tab(), Some(tab));
                assert!(state.group_text_highlight.borrow().is_none());
                assert!(!state.story_writes_suspended.get());
                menu(MenuCommand::CloseTab);
                assert_eq!(state.active_document_tab(), Some(tab));
                unsafe { let _ = SetFocus(Some(hwnd)); }
                invalidate(hwnd);
                let _ = unsafe { UpdateWindow(hwnd) };
                let source = state.preview.borrow().verified_view_source().unwrap();
                assert_eq!(source.path, path.canonicalize().unwrap());
                let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
                let assert_clean_source = || {
                    let preview = state.preview.borrow();
                    assert_eq!(state.active_document_tab(), Some(tab));
                    assert_eq!(preview.document_version(), version);
                    assert_eq!(preview.file_path(), Some(path.as_path()));
                    assert_eq!(preview.verified_view_source().unwrap(), source);
                    assert!(!preview.has_unsaved_changes());
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), modified);
                };
                assert_clean_source();
                assert!(state.document_file_session().save_dialog_target(false).is_none());
                assert!(state.group_text_highlight.borrow().is_none());
                let count = N014_UNCHANGED_SAVE_COUNT.get();
                let stock_notice = state.preview.borrow().notice().map(str::to_owned);
                menu(MenuCommand::Save);
                assert_eq!(N014_UNCHANGED_SAVE_COUNT.get(), count + 1, "stock clean Save");
                assert_eq!(state.preview.borrow().notice(), stock_notice.as_deref());
                assert_clean_source();

                picture_boundary_click(&window, group.bounds, false);
                assert!(matches!(state.group_text_highlight.borrow().as_ref().map(|s| &s.hit),
                    Some(GroupTextHit::Direct(hit)) if hit == &group));
                let group_notice = state.preview.borrow().notice().map(str::to_owned);
                menu(MenuCommand::Save);
                assert_eq!(N014_UNCHANGED_SAVE_COUNT.get(), count + 2, "clean Save with group highlight");
                assert_eq!(state.preview.borrow().notice(), group_notice.as_deref());
                assert!(state.group_text_highlight.borrow().is_none());
                assert!(!state.story_writes_suspended.get());
                assert_clean_source();
                invalidate(hwnd);
                let _ = unsafe { UpdateWindow(hwnd) };
                let displaced = path.with_extension(format!("{extension}.old"));
                let x = group.bounds.x + group.bounds.width / 2.0;
                let y = group.bounds.y + group.bounds.height / 2.0;
                let before_replace = state.group_paint_frame.get().expect("painted before replacement");
                assert!(state.group_hit_in_painted_frame(hwnd, &state.preview.borrow(), x, y).is_some());
                std::fs::rename(&path, &displaced).unwrap();
                std::fs::copy(&displaced, &path).unwrap();
                {
                    let preview = state.preview.borrow();
                    assert!(state.current_group_frame(hwnd, &preview) == Some(before_replace));
                    assert_eq!(preview.direct_group_text_hit(x, y), Some(group.clone()));
                    assert!(!preview.group_file_is_current());
                }
                picture_boundary_click(&window, group.bounds, false);
                assert!(state.group_text_highlight.borrow().is_none());
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(std::fs::read(displaced).unwrap(), bytes);
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[path = "window_group_text_box_view_test.rs"]
mod group_text_box_view_test;

#[path = "window_rectangle_set_test.rs"]
mod rectangle_set_test;

#[path = "window_cell_text_box_test.rs"]
mod cell_text_box_test;

#[test]
fn n014_group_text_hit_keeps_direct_rectangle_edit_closed_in_both_formats() {
    on_worker_desktop("n014_group_text_hit_keeps_direct_rectangle_edit_closed_in_both_formats", || {
        use jueony_editor_native::{DocumentFormat, open};

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/grouped-textbox.hwpx")).unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();

        for (format, name) in [(DocumentFormat::Hwp, "group.hwp"), (DocumentFormat::Hwpx, "group.hwpx")] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let (version, bounds) = {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert!(page.text_boxes.is_empty(), "{format:?}");
                // The synthetic label locates a mouse point only.
                let run = page.text.iter().find(|run| run.text.contains("그룹 표시")).unwrap();
                (preview.document_version(), run.bounds)
            };
            picture_boundary_click(&window, bounds, false);
            let f2 = windows::Win32::UI::Input::KeyboardAndMouse::VK_F2;
            assert!(!state.rectangle_caret_key(hwnd, WPARAM(f2.0 as usize), LPARAM(0)), "{format:?}");
            assert!(state.rectangle_caret.get().is_none(), "{format:?}");
            assert!(!state.story_writes_suspended.get(), "{format:?}");
            {
                let preview = state.preview.borrow();
                assert!(preview.visible_selected_text_box().is_none(), "{format:?}");
                assert!(preview.selected_text_box_for_edit().is_err(), "{format:?}");
                assert_eq!(preview.document_version(), version, "{format:?}");
                assert!(!preview.has_unsaved_changes(), "{format:?}");
            }
            assert_eq!(std::fs::read(path).unwrap(), bytes, "{format:?}");
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn n015_rectangle_triple_ctrl_click_tracks_order_without_edit_focus() {
    on_worker_desktop("n015_rectangle_triple_ctrl_click_tracks_order_without_edit_focus", || {
        use jueony_editor_native::{DocumentFormat, open};

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/direct-body-rectangle-triple.hwpx")).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, name) in [(DocumentFormat::Hwp, "triple.hwp"), (DocumentFormat::Hwpx, "triple.hwpx")] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let [first, second, third] = state.preview.borrow().page().unwrap().basic_rectangle_triple.unwrap();
            picture_boundary_click(&window, third.bounds, false);
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [Some(third.owner), None, None]);
            picture_boundary_click(&window, first.bounds, true);
            picture_boundary_click(&window, second.bounds, true);
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [
                Some(third.owner), Some(first.owner), Some(second.owner),
            ]);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert_eq!(state.preview.borrow().rectangle_pair_highlights(), [None; 2]);
            picture_boundary_click(&window, first.bounds, true);
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [Some(third.owner), Some(second.owner), None]);
            assert!(state.create_document_tab(hwnd, None));
            state.change_tab_during_test_prompt(hwnd);
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [None; 3]);
            state.close_active_tab(hwnd);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn n015_rectangle_triple_reopens_exact_order_in_both_formats() {
    on_worker_desktop("n015_rectangle_triple_reopens_exact_order_in_both_formats", || {
        use jueony_editor_native::{DocumentFormat, open};
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "사각형 세 개" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/direct-body-rectangle-triple.hwpx")).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, name) in [(DocumentFormat::Hwp, "triple.hwp"), (DocumentFormat::Hwpx, "triple.hwpx")] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let [first, second, third] = state.preview.borrow().page().unwrap().basic_rectangle_triple.unwrap();
            picture_boundary_click(&window, third.bounds, false);
            picture_boundary_click(&window, first.bounds, true);
            picture_boundary_click(&window, second.bounds, true);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [
                Some(third.owner), Some(first.owner), Some(second.owner),
            ]);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn n015_rectangle_pair_ctrl_click_order_reopens_without_single_edit_focus() {
    on_worker_desktop("n015_rectangle_pair_ctrl_click_order_reopens_without_single_edit_focus", || {
        use jueony_editor_native::{DocumentFormat, open};
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let root = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "사각형 쌍" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/direct-body-rectangle-pair.hwpx")).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, name) in [(DocumentFormat::Hwp, "pair.hwp"), (DocumentFormat::Hwpx, "pair.hwpx")] {
            let path = root.path().join(name);
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let [first, second] = state.preview.borrow().page().unwrap().basic_rectangle_pair.unwrap();
            picture_boundary_click(&window, second.bounds, false);
            picture_boundary_click(&window, first.bounds, true);
            let ordered = [Some(second.owner), Some(first.owner)];
            assert_eq!(state.preview.borrow().rectangle_pair_highlights(), ordered);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            state.open_document_path(hwnd, path.clone());
            assert_eq!(state.preview.borrow().rectangle_pair_highlights(), ordered);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn native_protected_tabs_follow_path_owner_after_workspace_switch() {
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations};

    on_worker_desktop("native_protected_tabs_follow_path_owner_after_workspace_switch", || {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        let owner_root = scratch.path().join("owner");
        let other_root = scratch.path().join("other");
        for root in [&owner_root, &other_root] { std::fs::create_dir(root).unwrap(); }
        store.apply(WorkspaceCommand::CreateWorkspace { name: "원본 업무" }).unwrap();
        let owner = store.state().active_workspace().unwrap();
        store.set_work_root(owner, Some(&owner_root)).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = store.state().active_workspace().unwrap();
        store.set_work_root(other, Some(&other_root)).unwrap();

        let mut editor = jueony_editor_native::open();
        let document = editor.create_document().unwrap();
        let source = owner_root.join("owned.hwpx");
        let unrelated = other_root.join("other.hwp");
        for path in [&source, &unrelated] { editor.save_new_file(document, path.clone()).unwrap(); }
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(window.hwnd).unwrap();
        state.open_document_path(window.hwnd, source);
        let owned_tab = state.active_document_tab().unwrap();
        assert!(state.create_document_tab(window.hwnd, Some(unrelated)));

        let protect = |store: &WorkspaceStore, locked| {
            let root = store.state().workspace(owner).unwrap().work_root().unwrap();
            WorkspaceMutations::for_workspace(root, &directory, owner).unwrap()
                .protect_directory(&FolderRelativePath::root(), locked).unwrap();
        };
        let owned_label = || {
            state.tabs.borrow().as_ref().unwrap().session.entries().iter()
                .find(|entry| entry.id == owned_tab).unwrap().label.clone()
        };
        protect(&store, true);
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
        state.update_tab_name();
        assert!(owned_label().starts_with("[읽기 전용] "));
        assert_eq!(state.document_protection.get(), super::document_tab_session::TabProtection::Unprotected);
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        state.update_tab_name();
        assert!(owned_label().starts_with("[읽기 전용] "));
        state.cycle_document_tab(window.hwnd, false);
        assert_eq!(state.active_document_tab(), Some(owned_tab));
        assert_eq!(state.document_protection.get(), super::document_tab_session::TabProtection::ReadOnly);
        protect(&store, false);
        state.update_tab_name();
        assert_eq!(owned_label(), "owned.hwpx");
        assert_eq!(state.document_protection.get(), super::document_tab_session::TabProtection::Unprotected);
    });
}

#[test]
fn n023_style_popup_uses_the_screen_anchor_in_a_narrow_hwnd() {
    use crate::preview::body_font_menu::DECLARATION_POPUP_ANCHOR;
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
    use windows::Win32::UI::WindowsAndMessaging::{
        EndMenu, EnumThreadWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
        SendMessageW, WM_DPICHANGED,
    };

    thread_local! {
        static OBSERVED: Cell<Option<(RECT, bool)>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn find_menu(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let mut class = [0u16; 24];
        let length = unsafe { GetClassNameW(hwnd, &mut class) };
        if length > 0 && String::from_utf16_lossy(&class[..length as usize]) == "#32768"
            && unsafe { IsWindowVisible(hwnd) }.as_bool()
        {
            let rect = unsafe { &mut *(data.0 as *mut RECT) };
            if unsafe { GetWindowRect(hwnd, rect) }.is_ok() {
                return false.into();
            }
        }
        true.into()
    }

    unsafe extern "system" fn cancel_when_visible(hwnd: HWND, _: u32, timer: usize, _: u32) {
        let mut rect = RECT::default();
        unsafe {
            let thread = GetWindowThreadProcessId(hwnd, None);
            let _ = EnumThreadWindows(thread, Some(find_menu), LPARAM((&raw mut rect) as isize));
            let _ = KillTimer(Some(hwnd), timer);
            let state = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref().unwrap();
            OBSERVED.set(Some((rect, state.file_prompt.get())));
            let _ = EndMenu();
        }
    }

    on_worker_desktop("n023_style_popup_uses_the_screen_anchor_in_a_narrow_hwnd", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let mut editor = jueony_editor_native::open();
        let mut tabs = Vec::new();
        for (name, text, format) in [("first.hwp", "첫째 문서", DocumentFormat::Hwp),
            ("second.hwpx", "둘째 문서", DocumentFormat::Hwpx)] {
            let version = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: text,
            }).unwrap();
            let bytes = editor.encode_document(version, format).unwrap();
            let path = scratch.path().join(name);
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            tabs.push((state.active_document_tab(), path, bytes, text));
        }
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let handle = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST) };
        assert!(unsafe { GetMonitorInfoW(handle, &mut monitor) }.as_bool());
        let work = monitor.rcWork;

        for (dpi, desired_width, index) in [(96, 1040, 1), (144, 640, 1), (192, 560, 0), (96, 1040, 1)] {
            if state.active_document_tab() != tabs[index].0 {
                state.cycle_document_tab(hwnd, index == 0);
            }
            let (tab, path, bytes, text) = &tabs[index];
            assert_eq!(state.active_document_tab(), *tab);
            if state.preview.borrow().capture_body_style_selection().is_err() {
                shortcut(state, hwnd, VK_RIGHT.0, false, true);
            }
            assert!(!state.preview.borrow().capture_body_style_selection().unwrap().declarations.is_empty());
            let width = desired_width.min(work.right - work.left - 24);
            let height = 620.min(work.bottom - work.top - 24);
            let frame = RECT { right: work.right - 4, bottom: work.bottom - 4,
                left: work.right - 4 - width, top: work.bottom - 4 - height };
            TEST_WINDOW_DPI.set(Some((hwnd, dpi)));
            unsafe {
                SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM((dpi | dpi << 16) as usize)),
                    Some(LPARAM(&frame as *const RECT as isize)));
            }
            let mut measured = RECT::default();
            unsafe { GetWindowRect(hwnd, &mut measured).unwrap(); }
            assert_eq!(measured.right - measured.left, width);
            window.draw_initial_frame().unwrap();
            let mut client = RECT::default();
            unsafe { GetClientRect(hwnd, &mut client).unwrap(); }
            let mut anchor = POINT { x: client.right - 2, y: client.bottom - 2 };
            assert!(unsafe { ClientToScreen(hwnd, &mut anchor) }.as_bool());
            window_body_style::set_test_style_menu_position(anchor);

            let target = state.preview.borrow().body_formatting_target();
            let before = state.preview.borrow().document_version();
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, *text);
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x935, 100, Some(cancel_when_visible)) }, 0);
            command(hwnd, MenuCommand::ParagraphStyle);
            unsafe { let _ = KillTimer(Some(hwnd), 0x935); }
            assert_eq!(DECLARATION_POPUP_ANCHOR.take(), Some((hwnd, anchor.x, anchor.y)));
            let (rect, modal) = OBSERVED.take().expect("native popup was not observed");
            assert!(modal);
            assert!(rect.left < rect.right && rect.top < rect.bottom);
            assert!(rect.left >= work.left && rect.right <= work.right
                && rect.top >= work.top && rect.bottom <= work.bottom, "{rect:?}, work area {work:?}");
            assert_eq!(state.active_document_tab(), *tab);
            assert!(state.preview.borrow().matches_body_formatting_target(&target));
            assert_eq!(state.preview.borrow().document_version(), before);
            assert_eq!(std::fs::read(path).unwrap(), *bytes);
            println!("DPI={dpi}, width={width}, tab={tab:?}, anchor={anchor:?}, menu={rect:?}");
        }
        TEST_WINDOW_DPI.take();
    });
}

#[test]
fn n023_body_caret_uses_one_device_scale_in_a_narrow_hwnd() {
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, WM_DPICHANGED};

    on_worker_desktop("n023_body_caret_uses_one_device_scale_in_a_narrow_hwnd", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let mut editor = jueony_editor_native::open();
        let original_text = "한😀글 N023 본문";
        let make = |editor: &mut jueony_editor_native::Jueony, name: &str, text: &str, format| {
            let version = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: text,
            }).unwrap();
            let bytes = editor.encode_document(version, format).unwrap();
            let path = scratch.path().join(name);
            std::fs::write(&path, &bytes).unwrap();
            (path, bytes)
        };
        let (primary, original) = make(&mut editor, "primary.hwp", original_text, DocumentFormat::Hwp);
        let (neighbor, other) = make(&mut editor, "neighbor.hwpx", "다른 탭", DocumentFormat::Hwpx);
        assert!(state.create_document_tab(hwnd, Some(neighbor.clone())));
        let neighbor_tab = state.active_document_tab();
        assert!(state.create_document_tab(hwnd, Some(primary.clone())));
        let primary_tab = state.active_document_tab();
        assert_ne!(primary_tab, neighbor_tab);
        state.attach_tsf(hwnd);
        shortcut(state, hwnd, VK_RIGHT.0, false, false);
        shortcut(state, hwnd, VK_RIGHT.0, false, false);
        let before = state.preview.borrow().document_version();
        state.view.set(View::fit());

        let check = |dpi: u32, width: i32, expected_tab, text: &str| {
            let frame = RECT { left: 24, top: 36, right: 24 + width, bottom: 836 };
            TEST_WINDOW_DPI.set(Some((hwnd, dpi)));
            unsafe {
                SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM((dpi | dpi << 16) as usize)),
                    Some(LPARAM(&frame as *const RECT as isize)));
            }
            let mut measured = RECT::default();
            unsafe { GetWindowRect(hwnd, &mut measured).unwrap(); }
            assert_eq!(measured.right - measured.left, width);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.active_document_tab(), expected_tab);
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.text, text);
            let model = preview.active_caret_at(snapshot.caret).unwrap();
            assert_eq!(model.page_index, preview.page().unwrap().index);
            let position = snapshot.text[..snapshot.caret].encode_utf16().count() as i32;
            assert_eq!(position, if expected_tab == primary_tab { 3 } else { 0 });
            if expected_tab == primary_tab { assert_eq!(snapshot.version, before); }
            let size = state.document_client_size(hwnd).unwrap();
            let tabs = state.tab_height.get();
            let scale = dpi as f32 / 96.0;
            let page = state.view.get().page(size.width as f32 / scale, (size.height - tabs) as f32 / scale, preview.sheet());
            let mut origin = POINT::default();
            assert!(unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool());
            let expected = (
                origin.x + state.document_client_left(hwnd) + ((page.left + model.x as f32 * page.zoom) * scale).round() as i32,
                origin.y + (((page.top + tabs as f32 / scale) + model.y as f32 * page.zoom) * scale).round() as i32,
            );
            let (viewport, carets) = state.tsf.borrow().as_ref().unwrap().geometry_snapshot();
            let viewport = viewport.unwrap();
            let [caret] = carets.as_slice() else { panic!("expected one caret at {dpi} DPI, got {}", carets.len()) };
            assert_eq!(caret.position, position);
            assert!(!caret.clipped, "{dpi} DPI {width}px");
            assert!(caret.screen.left >= viewport.left && caret.screen.right <= viewport.right
                && caret.screen.top >= viewport.top && caret.screen.bottom <= viewport.bottom);
            assert!((caret.screen.left - expected.0).abs() <= 1 && (caret.screen.top - expected.1).abs() <= 1,
                "{dpi} DPI: actual {:?}, expected {expected:?}", caret.screen);
            assert_eq!(viewport.top, origin.y + tabs as i32);
            println!("synthetic DPI {dpi}, width {width}px, page {}, UTF-16 {position}, caret {:?}",
                model.page_index, caret.screen);
            caret.screen
        };
        let at_start = check(96, 1100, primary_tab, original_text);
        check(144, 690, primary_tab, original_text);
        check(192, 600, primary_tab, original_text);
        state.cycle_document_tab(hwnd, true);
        check(192, 600, neighbor_tab, "다른 탭");
        state.cycle_document_tab(hwnd, false);
        let restored = check(96, 1100, primary_tab, original_text);
        assert_eq!(restored, at_start);
        assert_eq!(state.preview.borrow().document_version(), before);
        assert_eq!(std::fs::read(primary).unwrap(), original);
        assert_eq!(std::fs::read(neighbor).unwrap(), other);
        TEST_WINDOW_DPI.take();
    });
}

#[test]
fn g114_whole_table_clipboard_roundtrip_with_one_undo() {
    use crate::clipboard::{ClipboardCommand, ClipboardError, TextClipboard, SYNTHETIC_TABLE_PASTE, SYNTHETIC_TABLE_WRITE, SYNTHETIC_TEXT_CUT};
    struct PublishedOnly<'a>(&'a Cell<bool>);

    impl TextClipboard for PublishedOnly<'_> {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> { unreachable!() }
        fn write(&mut self, _: &str) -> std::result::Result<(), ClipboardError> { unreachable!() }

        fn write_table_fragment(&mut self, _: &jueony_editor_native::PlainTableFragment) -> std::result::Result<(), ClipboardError> {
            self.0.set(true);
            Ok(())
        }
    }

    struct ReplaceSourceAfterPublication<'a> {
        path: &'a std::path::Path,
        backup: &'a std::path::Path,
        replacement: &'a [u8],
        published: bool,
    }

    impl TextClipboard for ReplaceSourceAfterPublication<'_> {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> { unreachable!() }
        fn write(&mut self, _: &str) -> std::result::Result<(), ClipboardError> { unreachable!() }

        fn write_table_fragment(&mut self, _: &jueony_editor_native::PlainTableFragment) -> std::result::Result<(), ClipboardError> {
            self.published = true;
            std::fs::rename(self.path, self.backup).unwrap();
            std::fs::write(self.path, self.replacement).unwrap();
            Ok(())
        }
    }
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};

    on_test_desktop("G114TableClipboard", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let first = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: first, byte: 0 };
        for (format, extension, via_menu) in [
            (DocumentFormat::Hwp, "hwp", false),
            (DocumentFormat::Hwp, "hwp", true),
            (DocumentFormat::Hwpx, "hwpx", true),
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let mut author = jueony_editor_native::open();
            let blank = author.create_document().unwrap();
            let target_bytes = author.encode_document(blank, format).unwrap();
            let blank = author.open_document(&target_bytes).unwrap();
            let body = author.replace_text(jueony_editor_native::ReplaceText {
                version: blank, range: jueony_editor_native::TextRange { paragraph: first, bytes: 0..0 },
                replacement: "앞 문단🙂",
            }).unwrap();
            let split = author.split_paragraph(body, TextPosition { byte: "앞 문단🙂".len(), ..at }).unwrap();
            let created = author.insert_table_with_width(split.version, split.caret, 2, 2, PageLength(21_500)).unwrap();
            let mut version = created.version;
            for (row, column, text) in [(0, 0, "한🙂"), (0, 1, "둘"), (1, 0, "셋"), (1, 1, "넷")] {
                let paragraph = CellParagraph { table: created.table, row, column, paragraph: 0 };
                version = author.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: text,
                }).unwrap().version;
            }
            let filled = CellParagraph { table: created.table, row: 1, column: 1, paragraph: 0 };
            version = author.set_cell_fill(version, filled, Some([31, 76, 122])).unwrap();
            let source_bytes = author.encode_document(version, format).unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            let target = scratch.path().join(format!("target.{extension}"));
            std::fs::write(&source, &source_bytes).unwrap();
            std::fs::write(&target, &target_bytes).unwrap();
            if format == DocumentFormat::Hwpx {
                use std::io::{Cursor, Write};
                let mut package = zip::ZipWriter::new_append(Cursor::new(source_bytes.clone())).unwrap();
                package.start_file("Scripts/table-paragraph-reference.xml", zip::write::SimpleFileOptions::default()).unwrap();
                package.write_all(br#"<external paragraphId="1"/>"#).unwrap();
                let referenced = package.finish().unwrap().into_inner();
                let path = scratch.path().join("opaque-reference.hwpx");
                std::fs::write(&path, &referenced).unwrap();
                let opened = author.open_file(path.clone()).unwrap();
                assert!(author.extract_plain_table_fragment(opened, created.table).is_ok());
                assert!(author.prepare_plain_table_cut(opened, created.table).is_err());
                assert_eq!(std::fs::read(path).unwrap(), referenced);
            }
            if format == DocumentFormat::Hwp {
                let bound = author.open_file(source.clone()).unwrap();
                let fragment = author.prepare_plain_table_cut(bound, created.table).unwrap();
                let changed = author.replace_text(jueony_editor_native::ReplaceText {
                    version: bound, range: jueony_editor_native::TextRange { paragraph: first, bytes: 0..0 },
                    replacement: "새 ",
                }).unwrap();
                assert_eq!(
                    author.remove_plain_table_for_cut(bound, created.table, &fragment),
                    Err(jueony_editor_native::DocumentError::StaleVersion),
                );
                author.bind_workspace_edit_policy(changed, None, source.clone());
                assert_eq!(
                    author.prepare_plain_table_cut(changed, created.table),
                    Err(jueony_editor_native::DocumentError::ProtectedDocument),
                );
                assert_eq!(
                    author.remove_plain_table_for_cut(changed, created.table, &fragment),
                    Err(jueony_editor_native::DocumentError::ProtectedDocument),
                );
                assert_eq!(author.tables(changed, created.table.anchor).unwrap(), vec![created.table]);
            }
            state.open_document_path(hwnd, source.clone());
            window.draw_initial_frame().unwrap();
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let copy = || shortcut(state, hwnd, windows::Win32::UI::Input::KeyboardAndMouse::VK_C.0, true, false);
            let paste = || shortcut(state, hwnd, windows::Win32::UI::Input::KeyboardAndMouse::VK_V.0, true, false);
            let cut = || {
                if via_menu {
                    command(hwnd, MenuCommand::Cut);
                } else {
                    shortcut(state, hwnd, windows::Win32::UI::Input::KeyboardAndMouse::VK_X.0, true, false);
                }
            };
            click_table_cell(&window, 0, 0, false);
            let source_version = version();
            shortcut(state, hwnd, VK_F5.0, false, false);
            SYNTHETIC_TABLE_WRITE.set(Some(Ok(())));
            copy();
            assert_eq!(SYNTHETIC_TABLE_WRITE.take(), Some(Ok(())));
            SYNTHETIC_TABLE_WRITE.set(Some(Ok(())));
            cut();
            assert_eq!(SYNTHETIC_TABLE_WRITE.take(), Some(Ok(())));
            assert_eq!(version(), source_version);
            for key in [VK_RIGHT, VK_DOWN] { shortcut(state, hwnd, key.0, false, false); }
            assert_eq!(state.preview.borrow().selected_whole_table_for_copy(), Some(created.table));
            SYNTHETIC_TABLE_WRITE.set(Some(Err(ClipboardError::TransferFailed)));
            copy();
            assert!(SYNTHETIC_TABLE_WRITE.take().is_none());
            assert!(SYNTHETIC_TABLE_PASTE.take().is_none());
            SYNTHETIC_TABLE_WRITE.set(Some(Ok(())));
            copy();
            assert!(SYNTHETIC_TABLE_WRITE.take().is_none());
            let wire = SYNTHETIC_TABLE_PASTE.take().unwrap();
            assert_eq!(version(), source_version);
            assert_eq!(std::fs::read(&source).unwrap(), source_bytes);

            let publication_failure = Err(ClipboardError::TransferFailed);
            for error in [ClipboardError::Busy, ClipboardError::TransferFailed] {
                SYNTHETIC_TABLE_WRITE.set(Some(Err(error)));
                cut();
                assert!(SYNTHETIC_TABLE_WRITE.take().is_none(), "{extension}: the whole supported table did not reach publication");
                assert_eq!(version(), source_version);
                assert!(SYNTHETIC_TABLE_PASTE.take().is_none());
            }
            {
                let published = Cell::new(false);
                let checked = Cell::new(false);
                state.preview.borrow_mut().clipboard_with_tab_guard(
                    ClipboardCommand::Cut, &mut PublishedOnly(&published), || {
                        assert!(published.get());
                        checked.set(true);
                        false
                    },
                );
                assert!(published.get() && checked.get());
                assert_eq!(version(), source_version);
                assert_eq!(state.preview.borrow().selected_whole_table_for_copy(), Some(created.table));
                assert_eq!(std::fs::read(&source).unwrap(), source_bytes);

                let backup = scratch.path().join(format!("external-replacement-original.{extension}"));
                std::fs::rename(&source, &backup).unwrap();
                std::fs::write(&source, &target_bytes).unwrap();
                SYNTHETIC_TABLE_WRITE.set(Some(Ok(())));
                cut();
                assert_eq!(SYNTHETIC_TABLE_WRITE.take(), Some(Ok(())));
                assert_eq!(version(), source_version);
                std::fs::remove_file(&source).unwrap();
                std::fs::rename(&backup, &source).unwrap();

                let mut late = ReplaceSourceAfterPublication {
                    path: &source, backup: &backup, replacement: &source_bytes, published: false,
                };
                state.preview.borrow_mut().clipboard(ClipboardCommand::Cut, &mut late);
                assert!(late.published);
                assert_eq!(version(), source_version);
                assert_eq!(state.preview.borrow().selected_whole_table_for_copy(), Some(created.table));
                std::fs::remove_file(&source).unwrap();
                std::fs::rename(&backup, &source).unwrap();

                SYNTHETIC_TABLE_WRITE.set(Some(Ok(())));
                cut();
                assert!(SYNTHETIC_TABLE_WRITE.take().is_none());
                assert_eq!(SYNTHETIC_TABLE_PASTE.take().unwrap(), wire);
                assert_eq!(version().revision, source_version.revision + 1);
                SYNTHETIC_TABLE_WRITE.set(Some(publication_failure));
                SYNTHETIC_TEXT_CUT.set(Some(publication_failure));
                cut();
                assert_eq!(SYNTHETIC_TABLE_WRITE.take(), Some(publication_failure));
                assert_eq!(SYNTHETIC_TEXT_CUT.take(), Some(publication_failure));
                assert_eq!(version().revision, source_version.revision + 1);
                for (label, expected) in [("cut", false), ("cut-undo", true), ("cut-redo", false)] {
                    match label {
                        "cut-undo" => command(hwnd, MenuCommand::Undo),
                        "cut-redo" => command(hwnd, MenuCommand::Redo),
                        _ => (),
                    }
                    let saved = scratch.path().join(format!("{label}.{extension}"));
                    state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                    let reopened = author.open_file(saved).unwrap();
                    assert_eq!(author.paragraph(reopened, first), Ok("앞 문단🙂"));
                    assert_eq!(author.tables(reopened, created.table.anchor).unwrap().len(), usize::from(expected));
                    if format == DocumentFormat::Hwpx && !expected {
                        let saved_bytes = std::fs::read(scratch.path().join(format!("{label}.{extension}"))).unwrap();
                        assert_hwpx_cut_survivor_ids(&source_bytes, &saved_bytes);
                    }
                }
                assert_eq!(std::fs::read(&source).unwrap(), source_bytes);
            }

            state.open_document_path(hwnd, target.clone());
            let before = version();
            SYNTHETIC_TABLE_PASTE.set(Some(b"{} trailing".to_vec()));
            paste();
            assert!(SYNTHETIC_TABLE_PASTE.take().is_none());
            assert_eq!(version(), before);
            SYNTHETIC_TABLE_PASTE.set(Some(wire.clone()));
            paste();
            assert!(SYNTHETIC_TABLE_PASTE.take().is_none());
            assert_eq!(version().revision, before.revision + 1);
            for (label, expected) in [("pasted", true), ("undo", false), ("redo", true)] {
                match label {
                    "undo" => command(hwnd, MenuCommand::Undo),
                    "redo" => command(hwnd, MenuCommand::Redo),
                    _ => (),
                }
                let saved = scratch.path().join(format!("{label}.{extension}"));
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let reopened = author.open_file(saved).unwrap();
                let tables = author.tables(reopened, first).unwrap();
                assert_eq!(tables.len(), usize::from(expected));
                if let Some(&table) = tables.first() {
                    assert_eq!(author.extract_plain_table_fragment(reopened, table).unwrap().encode_clipboard().unwrap(), wire);
                    assert_eq!(author.cell_fill(reopened, CellParagraph { table, ..filled }), Ok(Some([31, 76, 122])));
                }
            }
            assert_eq!(std::fs::read(&target).unwrap(), target_bytes);
            let larger = author.open_document(&target_bytes).unwrap();
            let larger = author.insert_table_with_width(larger, at, 3, 3, PageLength(21_500)).unwrap();
            let larger_bytes = author.encode_document(larger.version, format).unwrap();
            let larger_path = scratch.path().join(format!("larger.{extension}"));
            std::fs::write(&larger_path, &larger_bytes).unwrap();
            state.open_document_path(hwnd, larger_path.clone());
            window.draw_initial_frame().unwrap();
            click_table_cell(&window, 0, 0, false);
            shortcut(state, hwnd, VK_F5.0, false, false);
            for key in [VK_RIGHT, VK_DOWN] { shortcut(state, hwnd, key.0, false, false); }
            let larger_version = version();
            assert!(!state.preview.borrow().cell_view_overlay().1.is_empty());
            assert_eq!(state.preview.borrow().selected_whole_table_for_copy(), None);
            SYNTHETIC_TABLE_WRITE.set(Some(publication_failure));
            SYNTHETIC_TEXT_CUT.set(Some(publication_failure));
            copy();
            cut();
            assert_eq!(SYNTHETIC_TABLE_WRITE.take(), Some(publication_failure));
            assert_eq!(SYNTHETIC_TEXT_CUT.take(), Some(publication_failure));
            assert_eq!(version(), larger_version);
            assert_eq!(std::fs::read(&larger_path).unwrap(), larger_bytes);
            println!("{extension} menu={via_menu}: clipboard roundtrip and 3×3 partial selection protection");
        }
    });
}

fn assert_hwpx_cut_survivor_ids(before: &[u8], after: &[u8]) {
    use std::{collections::BTreeMap, io::{Cursor, Read}};
    let parts = |bytes: &[u8]| -> BTreeMap<String, Vec<u8>> {
        let mut package = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..package.len()).map(|index| {
            let mut entry = package.by_index(index).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (entry.name().to_owned(), bytes)
        }).collect()
    };
    let mut original = parts(before);
    let mut saved = parts(after);
    const SECTION: &str = "Contents/section0.xml";
    let ids = |part: Vec<u8>| {
        let raw = std::str::from_utf8(&part).unwrap();
        let section = roxmltree::Document::parse(raw).unwrap();
        section.root_element().children().filter(|child| child.is_element())
            .map(|child| child.attribute("id").unwrap().parse::<u32>().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(ids(original.remove(SECTION).unwrap()), ids(saved.remove(SECTION).unwrap()), "HWPX surviving body IDs");
    assert_eq!(original, saved, "HWPX non-section entries changed");
}
