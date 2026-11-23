use super::*;
use jueony_editor_native::{DocumentFormat, DocumentSourceLocation, Paragraph};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

#[test]
fn inherited_story_edits_restore_win32_body_focus_in_both_formats() {
    on_test_desktop("InheritedStory", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
            verify_inherited_story(&window, kind);
        }
    });
}

fn verify_inherited_story(window: &Window, kind: HeaderFooterKind) {
    let (edit_command, original, replacement, neighbor_kind, neighbor_text, apply_sample):
        (_, _, _, _, _, unsafe extern "system" fn(HWND, u32, usize, u32)) = match kind {
        HeaderFooterKind::Header => (MenuCommand::EditHeader, "가😀다", "가새 머리말📝다",
            HeaderFooterKind::Footer, "꼬리 그대로", crate::story_dialog::apply_sample_story),
        HeaderFooterKind::Footer => (MenuCommand::EditFooter, "꼬리 그대로", "꼬리 새📝로",
            HeaderFooterKind::Header, "가😀다", crate::story_dialog::apply_sample_footer),
    };
    let hwnd = window.hwnd;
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
        let second = Paragraph { section: 1, index: 0 };
        let loaded = editor.open_document(bytes).unwrap();
        let target = editor.caret_rect(loaded, TextPosition { paragraph: second, byte: "둘".len() }).unwrap();
        assert_eq!(target.page_index, 1);
        let (width, height) = state.document_viewport(hwnd).unwrap();
        let view = state.view.get().page(width, height, state.preview.borrow().sheet());
        let scale = f64::from(dpi(hwnd)) / 96.0;
        let x = ((f64::from(view.left) + (target.x + 1.0) * f64::from(view.zoom)) * scale).round() as u16;
        let y = ((f64::from(view.top) + (target.y + target.height / 2.0) * f64::from(view.zoom)) * scale).round() as u16
            + state.tab_height.get() as u16;
        let point = LPARAM(((y as isize) << 16) | x as isize);
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
            SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
        }
        let (before, location, caret, anchor) = {
            let preview = state.preview.borrow();
            assert_eq!(preview.page().unwrap().index, 1);
            let (version, address, text) = preview.header_footer_for_edit(kind).unwrap().unwrap();
            assert_eq!(address.anchor.section, 0);
            assert_eq!(text, original);
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.paragraph, DocumentSourceLocation::Body(second));
            assert!(snapshot.caret > 0);
            (version, snapshot.paragraph, snapshot.caret, snapshot.anchor)
        };
        let command = |command: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)))
        };
        let timer = unsafe { SetTimer(Some(hwnd), 0x349, 30, Some(crate::story_dialog::cancel_sample_story)) };
        assert_ne!(timer, 0);
        command(edit_command);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        {
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.version, before);
            assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor), (location, caret, anchor));
            assert_eq!(preview.header_footer_for_edit(kind).unwrap().unwrap().2, original);
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let timer = unsafe { SetTimer(Some(hwnd), 0x349, 30, Some(apply_sample)) };
        assert_ne!(timer, 0);
        command(edit_command);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        {
            let preview = state.preview.borrow();
            assert_eq!(preview.page().unwrap().index, 1);
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!(snapshot.version.revision, before.revision + 1);
            assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor), (location, caret, anchor));
            assert_eq!(snapshot.text, "둘째 구역 본문");
            assert_eq!(preview.header_footer_for_edit(kind).unwrap().unwrap().2, replacement);
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        state.preview.borrow_mut().save_file().unwrap();
        let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
        let address = editor.page_header_footer(saved, 1, kind).unwrap().unwrap();
        assert_eq!(address.anchor.section, 0);
        assert_eq!(editor.page_header_footer(saved, 0, kind).unwrap(), Some(address));
        assert_eq!(editor.header_footer_text(saved, address).unwrap(), replacement);
        assert!(editor.header_footers(saved, 1).unwrap().is_empty());
        let neighbor = editor.page_header_footer(saved, 1, neighbor_kind).unwrap().unwrap();
        assert_eq!(editor.header_footer_text(saved, neighbor).unwrap(), neighbor_text);
        assert_eq!(editor.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap(), "본문 유지");
        assert_eq!(editor.paragraph(saved, Paragraph { section: 1, index: 0 }).unwrap(), "둘째 구역 본문");
        command(MenuCommand::Undo);
        let preview = state.preview.borrow();
        let (_, _, restored) = preview.header_footer_for_edit(kind).unwrap().unwrap();
        assert_eq!(restored, original);
        assert_eq!(unsafe { GetFocus() }, hwnd);
    }
}
