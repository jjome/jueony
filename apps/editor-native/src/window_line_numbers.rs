use super::*;
use jueony_editor_native::{LineNumberRestart, SectionLineNumbers};

impl WindowState {
    pub(super) fn capture_agent_line_number_request(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::agent_review::LineNumberTarget>, &'static str> {
        let captured = self.preview.borrow().current_section_line_numbers()
            .map_err(|_| "지원되는 HWPX 일반 본문 구역에 캐럿을 놓으세요.")?;
        let owner = self.preview.borrow().story_view_owner();
        let tab = self.active_document_tab().map(|id| id.get());
        let value = format!("{}, {}, {}, {}, {}", u8::from(captured.2.enabled), captured.2.restart as u8,
            captured.2.start, captured.2.interval, captured.2.distance);
        let label = format!("{}구역 · 표시(0/1), 재시작(쪽=1/구역=2), 시작 번호, 주기, 거리(HWPUNIT)", captured.1 + 1);
        let Some(input) = crate::story_dialog::edit_single_line(hwnd, "줄 번호 제안 설정 (HWPX)", &label, &value)
            .map_err(|_| "줄 번호 제안 설정 창을 열 수 없습니다.")? else { return Ok(None) };
        let settings = parse_settings(&input).ok_or("지원되는 줄 번호 설정을 입력하세요.")?;
        if settings == captured.2 { return Err("변경할 줄 번호 설정을 입력하세요."); }
        let target = crate::agent_review::LineNumberTarget { owner, tab, current: captured, settings };
        self.preview.borrow().check_agent_line_numbers(self.active_document_tab().map(|id| id.get()), &target)
            .map_err(|_| "확인한 구역이나 문서가 바뀌었습니다.")?;
        self.preview.borrow().preflight_agent_line_numbers(&target)
            .map_err(|_| "현재 구역에 이 줄 번호 설정을 안전하게 적용할 수 없습니다.")?;
        Ok(Some(target))
    }

    pub(super) fn change_section_line_numbers(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_section_line_numbers();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "HWPX의 가로쓰기 한 단 일반 본문에서 줄 번호를 설정하세요.");
        };
        let tab = self.active_document_tab();
        let owner = self.preview.borrow().story_view_owner();
        let epoch = self.manual_model_tab_epoch.get();
        let current = captured.2;
        let value = format!("{}, {}, {}, {}, {}", u8::from(current.enabled), current.restart as u8,
            current.start, current.interval, current.distance);
        let label = format!("{}구역 · 표시(0/1), 재시작(쪽=1/구역=2), 시작 번호, 주기, 거리(HWPUNIT)", captured.1 + 1);
        let input = match crate::story_dialog::edit_single_line(
            hwnd, "본문 줄 번호 (HWPX)", &label, &value,
        ) {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "줄 번호 설정 창을 열 수 없습니다."),
        };
        let Some(settings) = parse_settings(&input) else {
            return self.set_notice(hwnd, "표시, 다시 시작 방식, 시작 번호, 표시 주기, 거리를 쉼표로 구분해 입력하세요.");
        };
        if settings == current { return; }
        let target = crate::agent_review::LineNumberTarget { owner, tab: tab.map(|id| id.get()), current: captured, settings };
        let is_current = || self.manual_model_tab_epoch.get() == epoch && !self.tsf_is_composing()
            && self.preview.borrow().check_agent_line_numbers(self.active_document_tab().map(|id| id.get()), &target).is_ok();
        let stale = "확인한 구역이나 문서가 바뀌어 줄 번호를 적용하지 않았습니다.";
        if !is_current() { return self.set_notice(hwnd, stale); }
        let verified = self.preview.borrow().preflight_agent_line_numbers(&target);
        if verified.is_err() {
            return self.set_notice(hwnd, "현재 구역에 이 줄 번호 설정을 안전하게 적용할 수 없습니다.");
        }
        let comparison = target.comparison();
        match crate::model_dialog::confirm_manual_section_line_numbers(hwnd, &comparison.before, &comparison.after) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        if !self.drain_tsf(hwnd, true) || !is_current() { return self.set_notice(hwnd, stale); }
        let source = {
            let preview = self.preview.borrow();
            preview.file_path().map(|_| preview.reference_editor().hold_verified_source(captured.0)).transpose()
        };
        let Ok(_source) = source else { return self.set_notice(hwnd, stale); };
        let applied = self.preview.borrow_mut().apply_section_line_numbers(captured, settings);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(jueony_editor_native::DocumentError::StaleVersion) => self.set_notice(hwnd, "확인한 구역이나 문서가 바뀌어 줄 번호를 적용하지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "현재 구역에 적용할 수 없습니다. 시작 번호와 표시 주기는 1 이상, 거리는 왼쪽 여백 미만으로 지정하세요."),
        }
    }
}

pub(super) fn parse_settings(input: &str) -> Option<SectionLineNumbers> {
    let mut values = input.split(',').map(str::trim);
    let enabled = match values.next()? { "0" => false, "1" => true, _ => return None };
    let restart = match values.next()? {
        "1" => LineNumberRestart::Page,
        "2" => LineNumberRestart::Section,
        _ => return None,
    };
    let start = values.next()?.parse().ok()?;
    let interval = values.next()?.parse().ok()?;
    let distance = values.next()?.parse().ok()?;
    (values.next().is_none() && start != 0 && interval != 0 && distance <= 14173)
        .then_some(SectionLineNumbers { enabled, restart, start, interval, distance })
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::window_tabs_test::on_test_desktop;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetWindow, GetWindowTextW, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW,
    };

    #[test]
    fn native_line_number_menu_cancels_rejects_and_saves_to_hwpx() {
        on_test_desktop("SectionLineNumbers", |desktop| {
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
        use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};

        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째",
        }).unwrap();
        fixture.insert_section_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
        let hwp = fixture.encode(rhwp_wrap::DocumentFormat::Hwp).unwrap();
        let hwpx = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let mut editor = jueony_editor_native::open();
        let format = jueony_editor_native::DocumentFormat::Hwpx;
        let base = editor.open_document(&hwpx).unwrap();
        let neighbor = SectionLineNumbers { enabled: true, start: 11, distance: 450, ..Default::default() };
        let seeded = editor.set_section_line_numbers(base, 1, neighbor).unwrap();
        let fixture = editor.encode_document(seeded, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("source.hwpx");
        let hwp_path = scratch.path().join("source.hwp");
        std::fs::write(&hwp_path, &hwp).unwrap();
        window.state.preview.borrow_mut().open_file(hwp_path.clone()).unwrap();
        let hwp_version = window.state.preview.borrow().text_snapshot().unwrap().version;
        assert!(window.state.preview.borrow().current_section_line_numbers().is_err());
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::SectionLineNumbers as usize)), None) };
        assert!(window.state.preview.borrow().is_current_version(hwp_version));
        assert_eq!(std::fs::read(&hwp_path).unwrap(), hwp);
        let hwp_copy = scratch.path().join("copy.hwp");
        window.state.preview.borrow_mut().save_new_file(hwp_copy.clone()).unwrap();
        let reopened_hwp = editor.open_file(hwp_copy).unwrap();
        let original_hwp = editor.open_file(hwp_path).unwrap();
        assert_eq!(editor.page_layout(reopened_hwp, 0..2), editor.page_layout(original_hwp, 0..2));
        assert_eq!(editor.section_line_numbers(reopened_hwp, 0), Err(jueony_editor_native::DocumentError::Unsupported));
        std::fs::write(&path, &fixture).unwrap();
        {
            let mut preview = window.state.preview.borrow_mut();
            preview.open_file(path.clone()).unwrap();
            window.state.sync_active_tsf(&mut preview);
        }
        let captured = window.state.preview.borrow().current_section_line_numbers().unwrap();
        let answer = |input| answer_dialog(window.hwnd, input, false, None);
        answer(None);
        assert_eq!(window.state.preview.borrow().current_section_line_numbers(), Ok(captured));
        answer(Some("1, 2, 7, 0, 500"));
        assert_eq!(window.state.preview.borrow().current_section_line_numbers(), Ok(captured));
        answer_dialog(window.hwnd, Some("1, 2, 7, 1, 500"), false, Some(false));
        assert_eq!(window.state.preview.borrow().current_section_line_numbers(), Ok(captured));
        answer_dialog(window.hwnd, Some("1, 2, 7, 1, 500"), true, None);
        let revised = window.state.preview.borrow().current_section_line_numbers().unwrap();
        assert_eq!(revised.0.revision, captured.0.revision + 1);
        assert_eq!(revised.2, captured.2);
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
        let captured = window.state.preview.borrow().current_section_line_numbers().unwrap();
        answer_dialog(window.hwnd, Some("1, 2, 7, 1, 500"), false, Some(true));
        let actual = window.state.preview.borrow().current_section_line_numbers().unwrap();
        assert_eq!(actual.0.revision, captured.0.revision + 1);
        assert_eq!(actual.1, captured.1);
        assert_eq!(actual.2.start, 7);
        let output = scratch.path().join("updated.hwpx");
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.section_line_numbers(reopened, actual.1), Ok(actual.2));
        assert_eq!(editor.section_line_numbers(reopened, 1), Ok(neighbor));
        assert_eq!(editor.encode_document(reopened, jueony_editor_native::DocumentFormat::Hwp),
            Err(jueony_editor_native::DocumentError::ContentLoss));
        assert_eq!(std::fs::read(path).unwrap(), fixture);
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
        assert_eq!(window.state.preview.borrow().current_section_line_numbers().unwrap().2, captured.2);
    }

    fn answer_dialog(owner: HWND, input: Option<&'static str>, edit_before_confirming: bool, approve: Option<bool>) {
        thread_local! {
            static RESPONSE: Cell<Option<(Option<&'static str>, bool)>> = const { Cell::new(None) };
            static APPROVE: Cell<Option<bool>> = const { Cell::new(None) };
        }

        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner {
                return;
            }
            let mut title = [0u16; 64];
            let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
            if String::from_utf16_lossy(&title[..length]) == "본문 줄 번호 변경 확인" {
                let accept = APPROVE.take().unwrap_or(false);
                let button = if accept { IDOK } else { IDCANCEL };
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
                }
                return;
            }
            RESPONSE.with(|response| {
                let Some((input, edit_before_confirming)) = response.take() else { return };
                if edit_before_confirming {
                    let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                    state.preview.borrow_mut().committed_unit('x' as u16);
                }
                let button = input.map(|input| {
                    let text: Vec<_> = input.encode_utf16().chain([0]).collect();
                    unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(text.as_ptr())) }
                        .map_or(IDCANCEL, |_| IDOK)
                }).unwrap_or(IDCANCEL);
                unsafe {
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
                }
            });
        }

        RESPONSE.set(Some((input, edit_before_confirming)));
        APPROVE.set(approve);
        assert_ne!(unsafe { SetTimer(Some(owner), 0x358, 30, Some(respond)) }, 0);
        unsafe {
            SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::SectionLineNumbers as usize)), None);
            let _ = KillTimer(Some(owner), 0x358);
        }
        assert!(RESPONSE.take().is_none());
        assert!(APPROVE.take().is_none());
    }
}
