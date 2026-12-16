use super::*;
use jueony_editor_native::{PageBorderInclusion, PageBorderPages, SectionPageBorderPolicy};

impl WindowState {
    /// 쪽 테두리/배경: Hangul 2024's dialog on the caret section's setting; 설정 applies both tabs
    /// as one undo step, to the section, the document or a new section split at the caret.
    pub(super) fn page_border_dialog(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some((setting, section, sections)) = self.preview.borrow().page_border_setting() else {
            return self.set_notice(hwnd, "이 문서에서는 쪽 테두리/배경을 읽을 수 없습니다.");
        };
        self.file_prompt.set(true);
        let choice = crate::page_border_dialog::choose_page_border(hwnd, setting.clone(), sections);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        use crate::page_border_dialog::Scope;
        let result = match choice.scope {
            // 새 구역으로: 한글처럼 캐럿에서 구역을 나누고 새 구역에 설정을 준다(되돌리기 한 번).
            Scope::NewSection => self.preview.borrow_mut().set_page_border_in_new_section(&choice.setting).map(|()| true),
            Scope::Section => self.preview.borrow_mut().set_page_border_setting(Some(section), &choice.setting),
            Scope::Document => self.preview.borrow_mut().set_page_border_setting(None, &choice.setting),
        };
        match result {
            Ok(true) => {
                if choice.scope == Scope::NewSection {
                    let mut view = self.view.get();
                    view.reset_scroll();
                    self.view.set(view);
                }
                self.set_notice(hwnd, "쪽 테두리/배경을 바꿨습니다.");
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "쪽 테두리/배경을 바꿀 수 없습니다. 이 구역의 내용이나 그림 파일을 확인하세요."),
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    pub(super) fn change_section_page_border_policy(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_section_page_border_policy();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "현재 구역의 쪽 테두리 정책을 편집할 수 없습니다.");
        };
        let current = captured.2;
        let visible = match current.pages {
            PageBorderPages::All => 0,
            PageBorderPages::FirstOnly => 1,
            PageBorderPages::ExceptFirst => 2,
        };
        let flags = |slot: PageBorderInclusion| u8::from(slot.header) | (u8::from(slot.footer) << 1);
        let initial = format!("{visible}, {}, {}, {}", flags(current.both), flags(current.odd), flags(current.even));
        let value = match crate::story_dialog::edit_single_line(
            hwnd, "현재 구역 쪽 테두리 범위",
            "표시(0 모두/1 첫 쪽/2 첫 쪽 제외), 양쪽, 홀수, 짝수(0 제외/1 머리말/2 꼬리말/3 모두)",
            &initial,
        ) {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "쪽 테두리 범위 창을 열 수 없습니다."),
        };
        let Some(policy) = parse_policy(&value) else {
            return self.set_notice(hwnd, "표시 범위와 세 포함 값을 쉼표로 구분해 입력하세요.");
        };
        let applied = self.preview.borrow_mut().apply_section_page_border_policy(captured, policy);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 구역에 적용할 수 없습니다. 머리말·꼬리말 포함을 바꾸려면 쪽 기준 테두리가 필요합니다."),
        }
    }
}

pub(super) fn parse_policy(value: &str) -> Option<SectionPageBorderPolicy> {
    let mut values = value.split(',').map(str::trim);
    let pages = match values.next()? {
        "0" => PageBorderPages::All,
        "1" => PageBorderPages::FirstOnly,
        "2" => PageBorderPages::ExceptFirst,
        _ => return None,
    };
    let mut flags = || {
        let bits: u8 = values.next()?.parse().ok()?;
        (bits <= 3).then_some(PageBorderInclusion { header: bits & 1 != 0, footer: bits & 2 != 0 })
    };
    let policy = SectionPageBorderPolicy { pages, both: flags()?, odd: flags()?, even: flags()? };
    values.next().is_none().then_some(policy)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::window_tabs_test::on_test_desktop;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetWindow, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW,
    };

    #[test]
    fn native_page_border_policy_menu_applies_and_cancels() {
        on_test_desktop("PageBorderPolicy", |desktop| {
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
        let mut editor = jueony_editor_native::open();
        let fixture_bytes = include_bytes!("../tests/fixtures/section-default-tabs.hwpx");
        let fixture = editor.open_document(fixture_bytes).unwrap();
        let protected = editor.open_document(fixture_bytes).unwrap();
        let protected = editor.set_section_master_line(protected, 0, Some("보호 바탕쪽")).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        for (format, suffix) in [(jueony_editor_native::DocumentFormat::Hwp, "hwp"), (jueony_editor_native::DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("source.{suffix}"));
            let original = editor.encode_document(fixture, format).unwrap();
            let baseline = editor.open_document(&original).unwrap();
            let neighbor = editor.section_page_border_policy(baseline, 1).unwrap();
            std::fs::write(&input, &original).unwrap();
            {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(input.clone()).unwrap();
                window.state.sync_active_tsf(&mut preview);
            }
            let before = window.state.preview.borrow().current_section_page_border_policy().unwrap();
            answer(window.hwnd, None);
            assert_eq!(window.state.preview.borrow().current_section_page_border_policy(), Ok(before));
            answer(window.hwnd, Some("3, 3, 1, 2"));
            assert_eq!(window.state.preview.borrow().current_section_page_border_policy(), Ok(before));
            for (name, input) in [("first-only", "1, 3, 1, 2"), ("except-first", "2, 0, 2, 1")] {
                let before = window.state.preview.borrow().current_section_page_border_policy().unwrap();
                answer(window.hwnd, Some(input));
                let after = window.state.preview.borrow().current_section_page_border_policy().unwrap();
                assert_eq!(after.0.revision, before.0.revision + 1);
                assert_eq!(Some(after.2), parse_policy(input));
                let saved = scratch.path().join(format!("{name}.{suffix}"));
                window.state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let reopened = editor.open_file(saved).unwrap();
                assert_eq!(editor.section_page_border_policy(reopened, before.1), Ok(after.2));
                assert_eq!(editor.section_page_border_policy(reopened, 1), Ok(neighbor));
                assert_eq!(editor.page_layout(reopened, 1..2), editor.page_layout(baseline, 1..2));
                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
                assert_eq!(window.state.preview.borrow().current_section_page_border_policy().unwrap().2, before.2);
                let undone = window.state.preview.borrow().current_section_page_border_policy();
                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
                assert_eq!(window.state.preview.borrow().current_section_page_border_policy(), undone);
            }
            assert_eq!(std::fs::read(input).unwrap(), original);

            let protected_file = scratch.path().join(format!("protected.{suffix}"));
            let protected_bytes = editor.encode_document(protected, format).unwrap();
            std::fs::write(&protected_file, &protected_bytes).unwrap();
            window.state.preview.borrow_mut().open_file(protected_file.clone()).unwrap();
            let version = window.state.preview.borrow().body_insertion().unwrap().0;
            assert!(window.state.preview.borrow().current_section_page_border_policy().is_err());
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::SectionPageBorderPolicy as usize)), None) };
            assert_eq!(window.state.preview.borrow().body_insertion().unwrap().0, version);
            assert_eq!(std::fs::read(protected_file).unwrap(), protected_bytes);
        }
    }

    fn answer(owner: HWND, input: Option<&'static str>) {
        thread_local! {
            static RESPONSE: Cell<Option<Option<&'static str>>> = const { Cell::new(None) };
        }

        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some(input) = RESPONSE.take() else { return };
            let button = input.map(|input| {
                let text: Vec<_> = input.encode_utf16().chain([0]).collect();
                unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(text.as_ptr())) }.map_or(IDCANCEL, |_| IDOK)
            }).unwrap_or(IDCANCEL);
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
            }
        }

        RESPONSE.set(Some(input));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x359, 30, Some(respond)) }, 0);
        unsafe {
            SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::SectionPageBorderPolicy as usize)), None);
            let _ = KillTimer(Some(owner), 0x359);
        }
        assert!(RESPONSE.take().is_none());
    }
}
