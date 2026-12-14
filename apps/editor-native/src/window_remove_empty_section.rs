use super::*;
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2};

impl WindowState {
    pub(super) fn remove_empty_section(&self, hwnd: HWND) {
        let target = self.preview.borrow().empty_section_at_caret();
        let Ok(target) = target else {
            return self.set_notice(hwnd, "선택 없이 호환되는 빈 중간 또는 마지막 구역의 본문에 캐럿을 놓으세요.");
        };
        let section = target.1.paragraph.section + 1;
        let prompt = format!("{section}번째 구역과 그 빈 쪽을 삭제할까요?");
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        let confirmed = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("현재 빈 구역 삭제"), MB_YESNO | MB_DEFBUTTON2)
        } == IDYES;
        if !confirmed {
            return;
        }
        let applied = self.preview.borrow_mut().remove_captured_empty_section(target);
        if applied.is_err() {
            return self.set_notice(hwnd, "현재 문서나 구역이 바뀌었거나 빈 구역 삭제 조건을 충족하지 않습니다.");
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(in crate::window) mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetMenuItemCount, GetMenuItemID, GetSubMenu,
        GetWindow, IDNO, SendMessageW,
    };

    #[test]
    fn native_empty_section_menu_cancels_approves_and_reopens_both_formats() {
        super::super::window_tabs_test::on_worker_desktop("native_empty_section_menu_cancels_approves_and_reopens_both_formats", || exercise(false));
    }

    #[test]
    fn native_empty_section_menu_removes_final_section() {
        super::super::window_tabs_test::on_worker_desktop(
            "native_empty_section_menu_removes_final_section", || exercise(true),
        );
    }

    fn exercise(final_section: bool) {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
        let edit_menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
        assert!((0..unsafe { GetMenuItemCount(Some(edit_menu)) }).any(|i|
            (unsafe { GetMenuItemID(edit_menu, i) }) == MenuCommand::RemoveEmptySection as u32));
        let scratch = tempfile::tempdir().unwrap();
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let middle = BodyParagraph { section: 1, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: if final_section { "앞임" } else { "앞임뒤" },
        }).unwrap();
        fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: "앞".len() }).unwrap();
        if !final_section {
            fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: middle, byte: "임".len() }).unwrap();
        }
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: middle, bytes: 0.."임".len() }, replacement: "",
        }).unwrap();
        let mut editor = open();
        for (wire, format, suffix) in [
            (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
            (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
        ] {
            let source = scratch.path().join(format!("source.{suffix}"));
            let bytes = fixture.encode(wire).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let original = editor.open_file(source.clone()).unwrap();
            let layout = editor.page_layout(original, 0..if final_section { 2 } else { 3 }).unwrap();
            let version = {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(source.clone()).unwrap();
                preview.move_horizontal(Direction::Right, true);
                window.state.sync_active_tsf(&mut preview);
                assert!(preview.empty_section_at_caret().is_err());
                preview.current_page_setup().unwrap().0
            };
            dispatch(hwnd, MenuCommand::RemoveEmptySection);
            assert!(window.state.preview.borrow().is_current_version(version));
            click_middle(&window, &editor, original);
            let position = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
            assert_eq!(window.state.preview.borrow().empty_section_at_caret().unwrap(), (version, position));
            eprintln!("{suffix}: dispatch cancel");
            answer(hwnd, false);
            assert!(window.state.preview.borrow().is_current_version(version));
            assert_eq!(window.state.preview.borrow().page_count().unwrap(), layout.total_pages);
            eprintln!("{suffix}: dispatch approve");
            answer(hwnd, true);
            let moved = window.state.preview.borrow().body_insertion().unwrap();
            assert_eq!(moved.0.revision, version.revision + 1);
            assert_eq!(moved.1, TextPosition { paragraph: Paragraph { section: usize::from(!final_section), index: 0 }, byte: if final_section { "앞".len() } else { 0 } });
            let output = scratch.path().join(format!("removed.{suffix}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.encode_document(reopened, format).unwrap().get(..4), bytes.get(..4));
            let after = editor.page_layout(reopened, 0..layout.total_pages - 1).unwrap();
            assert_eq!(after.total_pages, layout.total_pages - 1);
            assert_eq!(after.pages[0], layout.pages[0]);
            if !final_section {
                let mut expected = layout.pages[2].clone();
                expected.index = 1;
                assert_eq!(after.pages[1], expected);
            }
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = window.state.preview.borrow();
                let version = preview.current_page_setup().unwrap().0;
                preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
            };
            assert_eq!(editor.page_layout(restored, 0..layout.total_pages).unwrap(), layout);
            let undone = window.state.preview.borrow().current_page_setup().unwrap().0;
            dispatch(hwnd, MenuCommand::Undo);
            assert!(window.state.preview.borrow().is_current_version(undone));
            assert_eq!(std::fs::read(source).unwrap(), bytes);

            let position = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
            let whitespace = editor.open_document(&bytes).unwrap();
            let whitespace = editor.paste_body(whitespace, position, position, " ").unwrap().version;
            let protected = editor.open_document(&bytes).unwrap();
            let protected = editor.set_section_master_line(protected, 1, Some("보호 바탕쪽")).unwrap();
            for (name, seed) in [("whitespace", whitespace), ("protected", protected)] {
                let path = scratch.path().join(format!("{name}.{suffix}"));
                let input = editor.encode_document(seed, format).unwrap();
                std::fs::write(&path, &input).unwrap();
                let loaded = editor.open_document(&input).unwrap();
                {
                    let mut preview = window.state.preview.borrow_mut();
                    preview.open_file(path.clone()).unwrap();
                    window.state.sync_active_tsf(&mut preview);
                }
                click_middle(&window, &editor, loaded);
                let before = window.state.preview.borrow().body_insertion().unwrap();
                assert!(window.state.preview.borrow().empty_section_at_caret().is_err());
                dispatch(hwnd, MenuCommand::RemoveEmptySection);
                assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), before);
                assert_eq!(std::fs::read(path).unwrap(), input);
            }
        }
    }

    pub(in crate::window) fn click_middle(window: &Window, editor: &jueony_editor_native::Jueony, original: jueony_editor_native::DocumentVersion) {
        let hwnd = window.hwnd;
        let mut preview = window.state.preview.borrow_mut();
        assert!(preview.browse_page(PageDirection::Next).unwrap());
        let position = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
        let rect = editor.caret_rect(original, position).unwrap();
        assert_eq!(rect.page_index, preview.page().unwrap().index);
        drop(preview);
        let (width, height) = window.state.document_viewport(hwnd).unwrap();
        let page = window.state.view.get().page(width, height, window.state.preview.borrow().sheet());
        let scale = dpi(hwnd) as f32 / 96.0;
        let x = ((page.left + (rect.x + 0.5) as f32 * page.zoom) * scale).ceil() as u16
            + window.state.document_client_left(hwnd) as u16;
        let y = ((page.top + (rect.y + rect.height / 2.0) as f32 * page.zoom) * scale).round() as u16
            + window.state.tab_height.get() as u16;
        let point = LPARAM((u32::from(x) | (u32::from(y) << 16)) as isize);
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
            SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
        }
        let mut preview = window.state.preview.borrow_mut();
        assert_eq!(preview.body_insertion().unwrap().1, position);
        window.state.sync_active_tsf(&mut preview);
        assert_eq!(preview.page().unwrap().index, rect.page_index);
    }

    fn dispatch(owner: HWND, menu: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
    }

    fn answer(owner: HWND, approve: bool) {
        thread_local! { static REPLY: Cell<Option<bool>> = const { Cell::new(None) }; }
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some(approve) = REPLY.get() else { return };
            let id = if approve { IDYES } else { IDNO };
            let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id.0) }) else { return };
            REPLY.set(None);
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(button, BM_CLICK, None, None);
            }
        }
        REPLY.set(Some(approve));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x372, 30, Some(respond)) }, 0);
        dispatch(owner, MenuCommand::RemoveEmptySection);
        let _ = unsafe { KillTimer(Some(owner), 0x372) };
        assert!(REPLY.take().is_none(), "the confirmation dialog did not open");
    }
}
