use super::*;
use jueony_editor_native::{DocumentFormat, Paragraph};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

#[test]
fn inherited_header_edit_restores_win32_body_focus_in_both_formats() {
    on_test_desktop("InheritedStory", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
        let mut editor = jueony_editor_native::open();
        let source = editor.open_document(fixture).unwrap();
        let hwp = editor.encode_document(source, DocumentFormat::Hwp).unwrap();
        for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", fixture.as_slice())] {
            let path = scratch.path().join(format!("inherited.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            let state = &window.state;
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            state.navigate_document_page(hwnd, PageDirection::Next);
            let (before, location, caret, anchor) = {
                let preview = state.preview.borrow();
                assert_eq!(preview.page().unwrap().index, 1);
                let (version, address, text) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
                assert_eq!(address.anchor.section, 0);
                assert_eq!(text, "가😀다");
                let snapshot = preview.text_snapshot().unwrap();
                (version, snapshot.paragraph, snapshot.caret, snapshot.anchor)
            };
            let timer = unsafe { SetTimer(Some(hwnd), 0x349, 30, Some(crate::story_dialog::apply_sample_story)) };
            assert_ne!(timer, 0);
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
            };
            command(MenuCommand::EditHeader);
            assert_eq!(unsafe { GetFocus() }, hwnd);
            {
                let preview = state.preview.borrow();
                assert_eq!(preview.page().unwrap().index, 1);
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.version.revision, before.revision + 1);
                assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor), (location, caret, anchor));
                assert_eq!(snapshot.text, "본문 유지");
                assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "가새 머리말📝다");
            }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            state.preview.borrow_mut().save_file().unwrap();
            let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
            let address = editor.page_header_footer(saved, 1, HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(address.anchor.section, 0);
            assert_eq!(editor.header_footer_text(saved, address).unwrap(), "가새 머리말📝다");
            assert_eq!(editor.paragraph(saved, Paragraph { section: 1, index: 0 }).unwrap(), "둘째 구역 본문");
            command(MenuCommand::Undo);
            let preview = state.preview.borrow();
            let (_, _, restored) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(restored, "가😀다");
            assert_eq!(unsafe { GetFocus() }, hwnd);
        }
    });
}
