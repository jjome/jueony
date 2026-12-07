use super::*;
use jueony_editor_native::{PageLength, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenuItemCount, GetMenuItemID, GetSubMenu, SendMessageW,
};

#[test]
fn hidden_win32_equal_columns_menu_round_trips_both_formats() {
    #[cfg(feature = "native-isolated-desktop-tests")]
    on_test_desktop("SectionColumns", |_| exercise_equal_columns_menu());
    #[cfg(not(feature = "native-isolated-desktop-tests"))]
    {
        let _window_class = super::TEST_WINDOW_CLASS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        exercise_equal_columns_menu();
    }
}

fn columns_fixture() -> rhwp_wrap::Document {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let text = "본문 조판 ".repeat(400);
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: &format!("{text}다음 구역"),
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: text.len() }).unwrap();
    let paper = fixture.section_page_setup(1).unwrap();
    fixture.set_section_page_setup(1, rhwp_wrap::SectionPageSetup {
        orientation: rhwp_wrap::PageOrientation::Landscape, ..paper
    }).unwrap();
    fixture
}

fn exercise_equal_columns_menu() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let file_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 0) };
    let ids = (0..unsafe { GetMenuItemCount(Some(file_menu)) })
        .map(|position| unsafe { GetMenuItemID(file_menu, position) })
        .collect::<Vec<_>>();
    let menu_id = MenuCommand::SectionTwoColumns as u32;
    let one_column_id = MenuCommand::SectionOneColumn as u32;
    assert_eq!(menu_id, 1511);
    assert_eq!(MenuCommand::ParagraphSpacingAfter as u32, 1512);
    assert_eq!(MenuCommand::EditObjectCaption as u32, 1513);
    assert_eq!(one_column_id, 1514);
    assert!(ids.windows(2).any(|pair| pair == [menu_id, one_column_id]));
    assert_eq!(MenuCommand::MergeBodySection as u32, 1508);
    assert_eq!(MenuCommand::ParagraphStyle as u32, 1509);
    let invoke = |id| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), Some(LPARAM(0))) };

    let fixture = columns_fixture();
    let text = fixture.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap();
    for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode(format).unwrap();
        let path = scratch.path().join(format!("columns.{suffix}"));
        std::fs::write(&path, &bytes).unwrap();
        let (base, _, old_setup) = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(path.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.current_page_setup().unwrap()
        };
        let mut editor = open();
        let original = editor.open_document(&bytes).unwrap();
        let old_page_count = window.state.preview.borrow().page_count().unwrap();
        let old_layout = editor.page_layout(original, 0..old_page_count).unwrap();
        let neighbor_setup = editor.section_page_setup(original, 1).unwrap();
        let caret = window.state.preview.borrow().body_insertion().unwrap().1;
        invoke(one_column_id);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), (base, caret));
        window.state.file_prompt.set(true);
        invoke(menu_id);
        window.state.file_prompt.set(false);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), (base, caret));
        invoke(menu_id);
        let (edited, count, reopened) = {
            let preview = window.state.preview.borrow();
            let (edited, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!((section, setup), (0, old_setup));
            assert_eq!(edited.revision, base.revision + 1);
            assert_eq!(preview.body_insertion().unwrap().1, caret);
            let reopened = preview.recovery_snapshot(edited).unwrap().restore(&mut editor).unwrap();
            (edited, preview.page_count().unwrap(), reopened)
        };
        assert_eq!(editor.section_columns(reopened, 0), Ok((2, PageLength(1200))));
        assert_eq!(editor.section_columns(reopened, 1), Ok((1, PageLength(0))));
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), neighbor_setup);
        let two_columns = editor.page_layout(reopened, 0..count).unwrap();
        let first_page = &two_columns.pages[0];
        assert!(first_page.text.iter().any(|run| run.bounds.x > first_page.size.width / 2.0));
        let mut neighbor = old_layout.pages.last().unwrap().clone();
        neighbor.index = count - 1;
        assert_eq!(two_columns.pages.last(), Some(&neighbor));
        invoke(menu_id);
        assert!(window.state.preview.borrow().is_current_version(edited));
        for (command, expected, pages) in [
            (MenuCommand::Undo, &old_layout, old_page_count),
            (MenuCommand::Redo, &two_columns, count),
        ] {
            invoke(command as u32);
            let preview = window.state.preview.borrow();
            let (current, _, _) = preview.current_page_setup().unwrap();
            let restored = preview.recovery_snapshot(current).unwrap().restore(&mut editor).unwrap();
            assert_eq!(&editor.page_layout(restored, 0..pages).unwrap(), expected);
        }
        let before_reset = window.state.preview.borrow().current_page_setup().unwrap().0;
        invoke(one_column_id);
        let (reset, reset_layout, reset_pages) = {
            let preview = window.state.preview.borrow();
            let (reset, section, setup) = preview.current_page_setup().unwrap();
            assert_eq!((section, setup), (0, old_setup));
            assert_eq!(reset.revision, before_reset.revision + 1);
            assert_eq!(preview.body_insertion().unwrap().1, caret);
            let reopened = preview.recovery_snapshot(reset).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.section_columns(reopened, 0), Ok((1, PageLength(0))));
            assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), neighbor_setup);
            let reset_pages = preview.page_count().unwrap();
            let layout = editor.page_layout(reopened, 0..reset_pages).unwrap();
            neighbor.index = reset_pages - 1;
            assert_eq!(layout.pages.last(), Some(&neighbor));
            let body = &layout.pages[..layout.pages.len() - 1];
            let left = body[0].text[0].bounds.x;
            assert!(body.iter().flat_map(|page| &page.text).all(|run| (run.bounds.x - left).abs() < 0.01));
            assert_eq!(body.iter().flat_map(|page| &page.text).map(|run| run.text.as_str()).collect::<String>(), text);
            (reset, layout, reset_pages)
        };
        invoke(one_column_id);
        assert!(window.state.preview.borrow().is_current_version(reset));
        for (command, expected, columns, pages) in [
            (MenuCommand::Undo, &two_columns, (2, PageLength(1200)), count),
            (MenuCommand::Redo, &reset_layout, (1, PageLength(0)), reset_pages),
        ] {
            invoke(command as u32);
            let preview = window.state.preview.borrow();
            let (version, _, _) = preview.current_page_setup().unwrap();
            let reopened = preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.section_columns(reopened, 0), Ok(columns));
            assert_eq!(&editor.page_layout(reopened, 0..pages).unwrap(), expected);
        }
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn section_columns_dialog_discovers_current_values_and_validates_or_cancels() {
    use windows::Win32::Foundation::HANDLE;
    on_test_desktop("SectionColumnsDialog", |desktop| {
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let result = std::panic::catch_unwind(exercise_columns_dialog);
        assert!(unsafe { SetThreadDesktop(previous) }.as_bool(),
            "SetThreadDesktop: {}", windows::core::Error::from_thread());
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_columns_dialog() {
    let scratch = tempfile::tempdir().unwrap();
    let window = Window::create().unwrap();
    let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(window.hwnd), 0) };
    assert!((0..unsafe { GetMenuItemCount(Some(menu)) }).any(|position| {
        (unsafe { GetMenuItemID(menu, position) }) == MenuCommand::SectionColumnsDialog as u32
    }));
    assert_eq!(MenuCommand::SectionColumnsDialog as u32, 1517);
    assert_eq!(MenuCommand::SectionOneColumn as u32, 1514);
    assert_eq!(MenuCommand::ResizePicture as u32, 1516);
    let fixture = columns_fixture();
    let mut editor = open();
    for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let source = scratch.path().join(format!("original.{suffix}"));
        let bytes = fixture.encode(format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let original = editor.open_file(source.clone()).unwrap();
        let total = editor.page_layout(original, 0..0).unwrap().total_pages;
        let before = editor.page_layout(original, 0..total).unwrap();
        let neighbor_setup = editor.section_page_setup(original, 1).unwrap();
        let (base, caret) = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(source.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.body_insertion().unwrap()
        };
        // Cancel, then a gap wider than a section stores, which keeps the dialog open until cancelled.
        for (sample, accept) in [(("2", "3.175"), false), (("3", "200"), true)] {
            submit_columns_dialog(&window, ("1", "8.0"), sample, accept);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.body_insertion().unwrap(), (base, caret));
            assert!(preview.dirty_version().is_none());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
        }
        submit_columns_dialog(&window, ("1", "8.0"), ("2", "3.175"), true);
        let edited = window.state.preview.borrow().body_insertion().unwrap();
        assert_eq!(edited.0.revision, base.revision + 1);
        assert_eq!(edited.1, caret);
        submit_columns_dialog(&window, ("2", "3.2"), ("2", "3.2"), true);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), edited);
        let output = scratch.path().join(format!("updated.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.section_columns(reopened, 0), Ok((2, PageLength(900))));
        assert_eq!(editor.section_columns(reopened, 1), Ok((1, PageLength(0))));
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), neighbor_setup);
        let total = editor.page_layout(reopened, 0..0).unwrap().total_pages;
        let after = editor.page_layout(reopened, 0..total).unwrap();
        let mut neighbor = before.pages.last().unwrap().clone();
        neighbor.index = total - 1;
        assert_eq!(after.pages.last(), Some(&neighbor));
        let first = &after.pages[0];
        assert!(first.text.iter().any(|run| run.bounds.x > first.size.width / 2.0));
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
        let preview = window.state.preview.borrow();
        let target = preview.body_insertion().unwrap();
        assert_eq!(preview.section_columns_at(target), Ok((1, PageLength(0))));
        let restored = preview.recovery_snapshot(target.0).unwrap().restore(&mut editor).unwrap();
        assert_eq!(editor.page_layout(restored, 0..before.total_pages).unwrap(), before);
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn submit_columns_dialog(
    window: &Window, initial: (&'static str, &'static str), input: (&'static str, &'static str), accept: bool,
) {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetDlgItemTextW, IDCANCEL, IDOK, IsWindow, KillTimer, SetDlgItemTextW, SetTimer,
    };
    type Entry = ((&'static str, &'static str), (&'static str, &'static str), bool);
    thread_local! {
        static ENTRY: Cell<Option<Entry>> = const { Cell::new(None) };
        static PASSED: Cell<bool> = const { Cell::new(false) };
    }
    // 단 설정's 단 개수 and 간격 fields.
    const COUNT: i32 = 3320;
    const GAP: i32 = 3350;
    unsafe extern "system" fn submit(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((initial, input, accept)) = ENTRY.get() else { return };
        let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), w!("단 설정")) }) else { return };
        let read = |id: i32| {
            let mut buffer = [0; 32];
            let size = unsafe { GetDlgItemTextW(dialog, id, &mut buffer) } as usize;
            String::from_utf16_lossy(&buffer[..size])
        };
        let shown = (read(COUNT), read(GAP));
        let write = |id: i32, value: &str| {
            let wide: Vec<_> = value.encode_utf16().chain([0]).collect();
            unsafe { SetDlgItemTextW(dialog, id, PCWSTR(wide.as_ptr())) }.is_ok()
        };
        let entered = write(COUNT, input.0) && write(GAP, input.1);
        PASSED.set(entered && shown.0 == initial.0 && shown.1 == initial.1);
        ENTRY.set(None);
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let command = if accept { IDOK } else { IDCANCEL };
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
        // An entry the dialog refuses keeps it open; close it as the user would.
        if unsafe { IsWindow(Some(dialog)) }.as_bool() {
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None) };
        }
    }
    ENTRY.set(Some((initial, input, accept)));
    PASSED.set(false);
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), 194, 10, Some(submit)) }, 0);
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::SectionColumnsDialog as usize)), None) };
    let _ = unsafe { KillTimer(Some(window.hwnd), 194) };
    assert!(PASSED.get(), "the registered dialog displayed and accepted its expected fields");
}
