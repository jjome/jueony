use super::*;

impl WindowState {
    pub(super) fn change_section_range_page_setup(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, active, _)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        let section = active + 1;
        let input = match crate::story_dialog::edit_single_line(
            hwnd, "용지 적용 구역 범위", "첫 구역, 끝 구역 (문서 순서, 1부터 시작)", &format!("{section}, {section}"),
        ) {
            Ok(Some(value)) => value,
            Ok(None) => return self.set_notice(hwnd, "구역 용지 설정을 취소했습니다."),
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let Some(sections) = parse_range(&input) else {
            return self.set_notice(hwnd, "첫 구역과 끝 구역을 쉼표로 나누어 오름차순으로 입력하세요.");
        };
        let initial = self.preview.borrow().page_setup_for_section_range(version, active, &sections);
        let Ok(initial) = initial else {
            return self.set_notice(hwnd, "현재 문서에 있는 구역 범위를 지정하세요.");
        };
        let title = format!("{}–{} 구역 용지 설정", sections.start + 1, sections.end);
        let updated = match crate::page_setup_dialog::edit_page_setup_with_title(hwnd, initial, &title) {
            Ok(Some(updated)) => updated,
            Ok(None) => return self.set_notice(hwnd, "구역 용지 설정을 취소했습니다."),
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let applied = self.preview.borrow_mut().apply_section_range_page_setup(version, active, sections, updated);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(View::fit());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "구역 용지 설정이 변경되지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "선택 범위에 용지 설정을 적용할 수 없습니다. 변경할 구역은 단순한 한 단이어야 합니다."),
        }
    }

    pub(super) fn change_all_section_page_setup(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, section, original)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        let updated = match crate::page_setup_dialog::edit_page_setup_with_title(hwnd, original, "전체 구역 용지 설정") {
            Ok(Some(updated)) => updated,
            Ok(None) => return self.set_notice(hwnd, "구역 용지 설정을 취소했습니다."),
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let applied = self.preview.borrow_mut().apply_all_section_page_setup(version, section, updated);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(View::fit());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "구역 용지 설정이 변경되지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "전체 구역에 용지 설정을 적용할 수 없습니다."),
        }
    }
}

pub(super) fn parse_range(value: &str) -> Option<std::ops::Range<usize>> {
    let (start, end) = value.split_once(',')?;
    let start = start.trim().parse::<usize>().ok()?;
    let end = end.trim().parse::<usize>().ok()?;
    (start != 0 && start <= end).then(|| start - 1..end)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetMenuItemID, GetMenuItemCount, GetSubMenu, GetWindow,
        GetDlgItem, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW, WM_COMMAND,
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
        let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 0) };
        let id = MenuCommand::AllSectionsPageSetup as u32;
        assert_eq!(id, 1549);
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
            assert_eq!(window.state.preview.borrow().notice(), Some("구역 용지 설정을 취소했습니다."));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x353, 30, Some(accept_unchanged)) }, 0);
            command(MenuCommand::AllSectionsPageSetup);
            assert_eq!(window.state.preview.borrow().notice(), Some("구역 용지 설정이 변경되지 않았습니다."));
            command(MenuCommand::Undo);
            assert!(window.state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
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

    #[test]
    fn selected_section_range_menu_validates_cancels_and_saves_both_formats() {
        on_test_desktop("SelectedSectionRange", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(exercise_range);
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    fn exercise_range() {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let command = |command: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
        let scratch = tempfile::tempdir().unwrap();
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let labels = ["앞쪽", "가운데 하나", "가운데 둘", "뒤쪽"];
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BodyParagraph { section: 0, paragraph: 0 }, bytes: 0..0 },
            replacement: &labels.concat(),
        }).unwrap();
        for (section, label) in labels.iter().take(3).enumerate() {
            fixture.insert_section_break(rhwp_wrap::TextPosition {
                paragraph: BodyParagraph { section, paragraph: 0 }, byte: label.len(),
            }).unwrap();
        }
        let mut first_selected = fixture.section_page_setup(1).unwrap();
        first_selected.margins.top = rhwp_wrap::PageLength(6300);
        fixture.set_section_page_setup(1, first_selected).unwrap();
        for (format, suffix) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let source = scratch.path().join(format!("input.{suffix}"));
            let original = fixture.encode(format).unwrap();
            std::fs::write(&source, &original).unwrap();
            let (version, _, setup) = {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(source.clone()).unwrap();
                window.state.sync_active_tsf(&mut preview);
                preview.current_page_setup().unwrap()
            };
            for (value, next, verdict) in [
                (None, None, "구역 용지 설정을 취소했습니다."),
                (Some("4, 2"), None, "첫 구역과 끝 구역을 쉼표로 나누어 오름차순으로 입력하세요."),
                (Some("2, 5"), None, "현재 문서에 있는 구역 범위를 지정하세요."),
                (Some("2, 3"), Some(false), "구역 용지 설정을 취소했습니다."),
            ] {
                run_range_dialog(hwnd, value, next);
                assert_eq!(window.state.preview.borrow().notice(), Some(verdict));
                command(MenuCommand::Undo);
                assert!(window.state.preview.borrow().is_current_version(version));
                assert_eq!(std::fs::read(&source).unwrap(), original);
            }
            run_range_dialog(hwnd, Some("2, 3"), Some(true));
            let (edited, section, current) = window.state.preview.borrow().current_page_setup().unwrap();
            assert_eq!((section, current), (0, setup));
            assert_eq!(edited.revision, version.revision + 1);
            let output = scratch.path().join(format!("edited.{suffix}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut editor = jueony_editor_native::open();
            let reopened = editor.open_file(output).unwrap();
            let mut applied = setup;
            applied.orientation = jueony_editor_native::PageOrientation::Landscape;
            applied.margins.left = jueony_editor_native::PageLength(7200);
            applied.margins.top = jueony_editor_native::PageLength(6300);
            for (index, expected) in [setup, applied, applied, setup].into_iter().enumerate() {
                assert_eq!(editor.section_page_setup(reopened, index), Ok(expected));
            }
            for (page, text) in editor.page_layout(reopened, 0..4).unwrap().pages.iter().zip(labels) {
                assert_eq!(page.text[0].text, text);
            }
            command(MenuCommand::Undo);
            let preview = window.state.preview.borrow();
            let undone = preview.current_page_setup().unwrap().0;
            let restored = preview.recovery_snapshot(undone).unwrap().restore(&mut editor).unwrap();
            let mut original_first = setup;
            original_first.margins.top = jueony_editor_native::PageLength(6300);
            assert_eq!(editor.section_page_setup(restored, 1), Ok(original_first));
            assert!(window.state.print_job.borrow().is_none());
            assert_eq!(editor.section_page_setup(restored, 2), Ok(setup));
            assert_eq!(std::fs::read(source).unwrap(), original);
            drop(preview);

            let mut complex = rhwp_wrap::open_document(&original).unwrap();
            complex.set_section_columns(1, 2, rhwp_wrap::PageLength(1200)).unwrap();
            let protected = complex.encode(format).unwrap();
            let complex_path = scratch.path().join(format!("two-columns.{suffix}"));
            std::fs::write(&complex_path, &protected).unwrap();
            let version = {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(complex_path.clone()).unwrap();
                window.state.sync_active_tsf(&mut preview);
                preview.current_page_setup().unwrap().0
            };
            run_range_dialog(hwnd, Some("2, 3"), Some(true));
            assert_eq!(window.state.preview.borrow().notice(),
                Some("선택 범위에 용지 설정을 적용할 수 없습니다. 변경할 구역은 단순한 한 단이어야 합니다."));
            command(MenuCommand::Undo);
            assert!(window.state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(complex_path).unwrap(), protected);
        }
    }

    fn run_range_dialog(owner: HWND, value: Option<&'static str>, next: Option<bool>) {
        thread_local! {
            static INPUT: Cell<Option<(Option<&'static str>, Option<bool>)>> = const { Cell::new(None) };
        }
        unsafe extern "system" fn submit(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner || unsafe { GetDlgItem(Some(dialog), 610) }.is_err() { return; }
            let Some((value, next)) = INPUT.take() else { return };
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                let button = value.map(|value| {
                    let value: Vec<_> = value.encode_utf16().chain([0]).collect();
                    SetDlgItemTextW(dialog, 610, PCWSTR(value.as_ptr())).map_or(IDCANCEL, |_| IDOK)
                }).unwrap_or(IDCANCEL);
                if let Some(apply) = next {
                    let callback = if apply { crate::page_setup_dialog::apply_landscape_in_test } else { cancel };
                    let _ = SetTimer(Some(owner), 0x365, 30, Some(callback));
                }
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
            }
        }

        INPUT.set(Some((value, next)));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x364, 30, Some(submit)) }, 0);
        unsafe {
            SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::SectionRangePageSetup as usize)), None);
            let _ = KillTimer(Some(owner), 0x364);
            let _ = KillTimer(Some(owner), 0x365);
        }
        assert!(INPUT.take().is_none());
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

    unsafe extern "system" fn accept_unchanged(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog != owner {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
            }
        }
    }
}
