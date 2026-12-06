use super::*;
use jueony_editor_native::{BackgroundParity::{Even, Odd}, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemID, GetSubMenu, SendMessageW};

#[test]
fn solid_background_menu_preserves_master_and_neighbor_in_both_formats() {
    on_test_desktop("SolidBackground", |desktop| {
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let result = std::panic::catch_unwind(exercise_master_line);
        assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    });
}

fn exercise_master_line() {
    let window = Window::create().unwrap();
    let file_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(window.hwnd), 0) };
    assert!((0..unsafe { GetMenuItemCount(Some(file_menu)) }).any(|position| {
        (unsafe { GetMenuItemID(file_menu, position) }) == MenuCommand::SectionSolidBackground as u32
    }));
    assert_eq!(MenuCommand::SectionSolidBackground as u32, 1520);
    assert_eq!(MenuCommand::SectionOddBackground as u32, 1525);
    assert_eq!(MenuCommand::SectionEvenBackground as u32, 1526);
    assert_eq!(MenuCommand::ResizePicture as u32, 1516);
    assert_eq!(MenuCommand::SectionColumnsDialog as u32, 1517);
    let scratch = tempfile::tempdir().unwrap();
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: "본문둘째 쪽다음 구역",
    }).unwrap();
    let second = fixture.insert_page_break(rhwp_wrap::TextPosition {
        paragraph: first, byte: "본문".len(),
    }).unwrap().insertion_end.unwrap().paragraph;
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: second, byte: "둘째 쪽".len() }).unwrap();
    let paper = fixture.section_page_setup(1).unwrap();
    fixture.set_section_page_setup(1, rhwp_wrap::SectionPageSetup {
        orientation: rhwp_wrap::PageOrientation::Landscape, ..paper
    }).unwrap();

    let mut editor = open();
    fixture.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
        text: "바탕쪽".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
        font_size: 1000, color: [0; 3], bold: false,
    })).unwrap();
    let command = |cmd| unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(cmd as usize)), None) };
    for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode(format).unwrap();
        let source = scratch.path().join(format!("master-source.{suffix}"));
        std::fs::write(&source, &bytes).unwrap();
        let original = editor.open_file(source.clone()).unwrap();
        let before = editor.page_layout(original, 0..3).unwrap();
        let base = {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(source.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
            preview.body_insertion().unwrap()
        };
        submit_background_dialog(&window, MenuCommand::SectionSolidBackground, "구역 단색 배경", "", "#123456", false);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), base);
        submit_background_dialog(&window, MenuCommand::SectionSolidBackground, "구역 단색 배경", "", "#XYZXYZ", true);
        assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), base);
        submit_background_dialog(&window, MenuCommand::SectionSolidBackground, "구역 단색 배경", "", "#CFE5FA", true);
        let added = window.state.preview.borrow().body_insertion().unwrap();
        assert_eq!(added.0.revision, base.0.revision + 1, "{format:?}: {:?}", window.state.preview.borrow().notice());
        assert_eq!(added.1, base.1);
        let color = [207, 229, 250];
        assert_eq!(window.state.preview.borrow().page().unwrap().solid_background.unwrap().1, color);
        let output = scratch.path().join(format!("background-updated.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.section_solid_background(reopened, 0), Ok(Some(color)));
        assert_eq!(editor.page_layout(reopened, 2..3).unwrap().pages[0], before.pages[2]);
        assert_eq!(editor.section_master_line(reopened, 0).unwrap().as_deref(), Some("바탕쪽"));
        command(MenuCommand::Undo);
        assert_eq!(window.state.preview.borrow().current_solid_background(None).unwrap().1, None);
        command(MenuCommand::Redo);
        assert_eq!(window.state.preview.borrow().current_solid_background(None).unwrap().1, Some(color));
        submit_background_dialog(&window, MenuCommand::SectionSolidBackground, "구역 단색 배경", "#CFE5FA", "", true);
        assert_eq!(window.state.preview.borrow().current_solid_background(None).unwrap().1, None);
        for (menu, title, rgb, code, parity, page) in [
            (MenuCommand::SectionOddBackground, "홀수 쪽 단색 배경", [207, 229, 250], "#CFE5FA", Odd, 0),
            (MenuCommand::SectionEvenBackground, "짝수 쪽 단색 배경", [235, 205, 179], "#EBCDB3", Even, 1),
        ] {
            submit_background_dialog(&window, menu, title, "", code, true);
            let version = window.state.preview.borrow().body_insertion().unwrap().0;
            let page_layout = window.state.preview.borrow().recovery_snapshot(version).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.section_parity_background(page_layout, 0, parity), Ok(Some(rgb)));
            assert_eq!(editor.page_layout(page_layout, page..page + 1).unwrap().pages[0].solid_background.unwrap().1, rgb);
        }
        let output = scratch.path().join(format!("parity.{suffix}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let colors = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(colors.pages[0].solid_background.unwrap().1, [207, 229, 250]);
        assert_eq!(colors.pages[1].solid_background.unwrap().1, [235, 205, 179]);
        assert_eq!(colors.pages[2], before.pages[2]);
        assert_eq!(editor.section_master_line(reopened, 0).unwrap().as_deref(), Some("바탕쪽"));
        for (menu, title, code, selected, opposite, opposite_color) in [
            (MenuCommand::SectionOddBackground, "홀수 쪽 단색 배경", "#CFE5FA", Odd, Even, [235, 205, 179]),
            (MenuCommand::SectionEvenBackground, "짝수 쪽 단색 배경", "#EBCDB3", Even, Odd, [207, 229, 250]),
        ] {
            submit_background_dialog(&window, menu, title, code, "", true);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.current_solid_background(Some(selected)).unwrap().1, None);
            assert_eq!(preview.current_solid_background(Some(opposite)).unwrap().1, Some(opposite_color));
            drop(preview);
            command(MenuCommand::Undo);
            let preview = window.state.preview.borrow();
            let version = preview.body_insertion().unwrap().0;
            let restored = preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.page_layout(restored, 0..3).unwrap(), colors);
        }
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}

fn submit_background_dialog(window: &Window, menu: MenuCommand, title: &'static str, initial: &'static str, input: &'static str, accept: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetDlgItemTextW, IDCANCEL, IDOK, KillTimer, SetDlgItemTextW, SetTimer,
    };
    thread_local! {
        static ENTRY: Cell<Option<(&'static str, &'static str, &'static str, bool)>> = const { Cell::new(None) };
        static PASSED: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn submit(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some((title, initial, input, accept)) = ENTRY.get() else { return };
        let title: Vec<_> = title.encode_utf16().chain([0]).collect();
        let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }) else { return };
        let mut original = [0; 32];
        let size = unsafe { GetDlgItemTextW(dialog, 610, &mut original) } as usize;
        let input: Vec<_> = input.encode_utf16().chain([0]).collect();
        let entered = unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(input.as_ptr())) }.is_ok();
        PASSED.set(entered && String::from_utf16_lossy(&original[..size]) == initial);
        ENTRY.set(None);
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let command = if accept { IDOK } else { IDCANCEL };
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
    }
    ENTRY.set(Some((title, initial, input, accept)));
    PASSED.set(false);
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), 194, 10, Some(submit)) }, 0);
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
    let _ = unsafe { KillTimer(Some(window.hwnd), 194) };
    assert!(PASSED.get(), "the registered dialog displayed and accepted its expected fields");
}
