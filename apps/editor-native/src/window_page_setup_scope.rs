use super::*;

impl WindowState {
    pub(super) fn change_all_section_page_setup(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, section, original)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        let updated = match crate::page_setup_dialog::edit_page_setup_with_title(hwnd, original, "전체 구역 용지 설정") {
            Ok(Some(updated)) => updated,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let applied = self.preview.borrow_mut().apply_all_section_page_setup(version, section, updated);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(View::fit());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "전체 구역에 용지 설정을 적용할 수 없습니다."),
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetMenu, GetMenuItemID, GetMenuItemCount, GetSubMenu, GetWindow,
        IDCANCEL, SendMessageW, WM_COMMAND,
    };

    #[test]
    fn all_section_page_setup_menu_cancels_and_saves_both_formats() {
        on_test_desktop("AllSectionsPageSetup", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(exercise);
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    fn exercise() {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let menu = unsafe { GetSubMenu(GetMenu(hwnd), 0) };
        let id = MenuCommand::AllSectionsPageSetup as u32;
        assert_eq!(id, 1530);
        assert!((0..unsafe { GetMenuItemCount(Some(menu)) }).any(|i| unsafe { GetMenuItemID(menu, i) } == id));
        let command = |command: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
        let scratch = tempfile::tempdir().unwrap();
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 구역뒤 구역",
        }).unwrap();
        fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph, byte: "앞 구역".len() }).unwrap();
        for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let source = scratch.path().join(format!("source.{suffix}"));
            let bytes = fixture.encode(format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let (version, _, original) = {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(source.clone()).unwrap();
                window.state.sync_active_tsf(&mut preview);
                preview.current_page_setup().unwrap()
            };
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x351, 30, Some(cancel)) }, 0);
            command(MenuCommand::AllSectionsPageSetup);
            assert!(window.state.preview.borrow().is_current_version(version));
            assert_ne!(unsafe {
                SetTimer(Some(hwnd), 0x352, 30, Some(crate::page_setup_dialog::apply_landscape_in_test))
            }, 0);
            command(MenuCommand::AllSectionsPageSetup);
            let (edited, section, setup) = window.state.preview.borrow().current_page_setup().unwrap();
            assert_eq!(edited.revision, version.revision + 1);
            assert_eq!(section, 0);
            assert_eq!(setup.orientation, jueony_editor_native::PageOrientation::Landscape);
            assert_eq!(setup.margins.left, jueony_editor_native::PageLength(7200));
            let output = scratch.path().join(format!("updated.{suffix}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut editor = jueony_editor_native::open();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.section_page_setup(reopened, 0), Ok(setup));
            assert_eq!(editor.section_page_setup(reopened, 1), Ok(setup));
            let layout = editor.page_layout(reopened, 0..2).unwrap();
            assert_eq!(layout.pages[0].text[0].text, "앞 구역");
            assert_eq!(layout.pages[1].text[0].text, "뒤 구역");
            command(MenuCommand::Undo);
            let preview = window.state.preview.borrow();
            let (undone, _, current) = preview.current_page_setup().unwrap();
            assert_eq!(current, original);
            let reopened = preview.recovery_snapshot(undone).unwrap().restore(&mut editor).unwrap();
            assert_eq!(editor.section_page_setup(reopened, 1), Ok(original));
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    }

    unsafe extern "system" fn cancel(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog != owner {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
            }
        }
    }
}
