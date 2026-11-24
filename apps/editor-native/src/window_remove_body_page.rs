use super::*;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

impl WindowState {
    pub(super) fn remove_body_page(&self, hwnd: HWND) {
        let captured = self.preview.borrow().capture_body_page_removal();
        let Ok((target, plan)) = captured else {
            return self.set_notice(hwnd, "표시된 쪽의 본문에 선택 없이 캐럿을 놓으세요. 지원되는 중간 쪽만 삭제할 수 있습니다.");
        };
        let tab = self.active_document_tab();
        let prompt = format!(
            "{}쪽의 다음 본문 문단과 그 쪽을 삭제할까요?\n\n{}",
            plan.page() + 1, plan.text(),
        );
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        let confirmed = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("현재 본문 쪽 삭제"), MB_YESNO | MB_DEFBUTTON2)
        } == IDYES;
        if !confirmed {
            return;
        }
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, "확인한 문서 탭이 바뀌어 삭제하지 않았습니다.");
        }
        let applied = self.preview.borrow_mut().apply_body_page_removal(target, plan);
        if applied.is_err() {
            return self.set_notice(hwnd, "확인한 쪽·캐럿·문서가 바뀌었거나 이웃 쪽을 보존할 수 없어 삭제하지 않았습니다.");
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::find_dialog::FindDirection;
    use jueony_editor_native::{DocumentFormat, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetWindow, IDNO, SendMessageW,
    };

    #[derive(Clone, Copy)]
    enum Reply { Cancel, Approve, ChangePage, Edit, TryTab }

    #[test]
    fn native_body_page_menu_checks_display_caret_and_stale_confirmation() {
        on_test_desktop("RemoveBodyPage", |desktop| {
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
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        assert!(state.create_document_tab(hwnd, None));
        let scratch = tempfile::tempdir().unwrap();
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞쪽삭제대상뒤쪽",
        }).unwrap();
        for (paragraph, text) in ["앞쪽", "삭제대상"].into_iter().enumerate() {
            fixture.insert_page_break(rhwp_wrap::TextPosition {
                paragraph: BodyParagraph { paragraph, ..first }, byte: text.len(),
            }).unwrap();
        }
        let mut editor = open();
        for (wire, format, suffix) in [
            (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
            (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
        ] {
            let source = scratch.path().join(format!("source.{suffix}"));
            let bytes = fixture.encode(wire).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let opened = editor.open_file(source.clone()).unwrap();
            let original = editor.page_layout(opened, 0..3).unwrap();
            let select_body = || {
                let mut preview = state.preview.borrow_mut();
                preview.open_file(source.clone()).unwrap();
                preview.find_body("삭제대상", FindDirection::Forward).unwrap();
                preview.move_horizontal(Direction::Left, false);
                state.sync_active_tsf(&mut preview);
                preview.capture_body_page_removal().unwrap().0.0
            };
            let initial = select_body();
            state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap();
            dispatch(hwnd, MenuCommand::RemoveBodyPage);
            assert!(state.preview.borrow().is_current_version(initial));
            state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap();
            answer(hwnd, Reply::Cancel);
            let tab = state.active_document_tab();
            answer(hwnd, Reply::TryTab);
            assert_eq!(state.active_document_tab(), tab);
            assert!(state.preview.borrow().is_current_version(initial));
            answer(hwnd, Reply::ChangePage);
            assert!(state.preview.borrow().is_current_version(initial));
            assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
            state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap();

            answer(hwnd, Reply::Edit);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, initial.revision + 1);
            assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
            let before = select_body();
            answer(hwnd, Reply::Approve);
            let applied = state.preview.borrow().body_insertion().unwrap();
            assert_eq!(applied.0.revision, before.revision + 1);
            assert_eq!(state.preview.borrow().page_count().unwrap(), 2);
            let output = scratch.path().join(format!("removed.{suffix}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            let after = editor.page_layout(reopened, 0..2).unwrap();
            let mut last = original.pages[2].clone();
            last.index = 1;
            assert_eq!(after.pages, [original.pages[0].clone(), last]);
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                let version = preview.body_insertion().unwrap().0;
                preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
            };
            assert_eq!(editor.page_layout(restored, 0..3).unwrap(), original);
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(opened, format).unwrap());
            assert_eq!(std::fs::read(source).unwrap(), bytes);

            let colored = editor.open_document(&bytes).unwrap();
            let colored = editor.set_section_solid_background(colored, 0, Some([42, 95, 148])).unwrap();
            let colored_path = scratch.path().join(format!("colored.{suffix}"));
            std::fs::write(&colored_path, editor.encode_document(colored, format).unwrap()).unwrap();
            let protected = {
                let mut preview = state.preview.borrow_mut();
                preview.open_file(colored_path).unwrap();
                preview.find_body("삭제대상", FindDirection::Forward).unwrap();
                preview.move_horizontal(Direction::Left, false);
                state.sync_active_tsf(&mut preview);
                preview.body_insertion().unwrap().0
            };
            dispatch(hwnd, MenuCommand::RemoveBodyPage);
            assert!(state.preview.borrow().is_current_version(protected));
            assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
        }
    }

    fn dispatch(owner: HWND, menu: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
    }

    fn answer(owner: HWND, reply: Reply) {
        thread_local! { static REPLY: Cell<Option<Reply>> = const { Cell::new(None) }; }
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some(reply) = REPLY.get() else { return };
            let id = if matches!(reply, Reply::Cancel | Reply::TryTab) { IDNO } else { IDYES };
            let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id.0) }) else { return };
            let Some(state) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }) else { return };
            // The test executes the same guard the live modal uses if its context changes.
            match reply {
                Reply::ChangePage => { let _ = state.preview.borrow_mut().browse_page(PageDirection::Next); }
                Reply::Edit => { state.preview.borrow_mut().committed_unit('x' as u16); }
                Reply::TryTab => state.cycle_document_tab(owner, false),
                Reply::Cancel | Reply::Approve => {}
            }
            REPLY.set(None);
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(button, BM_CLICK, None, None);
            }
        }
        REPLY.set(Some(reply));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x374, 30, Some(respond)) }, 0);
        dispatch(owner, MenuCommand::RemoveBodyPage);
        let _ = unsafe { KillTimer(Some(owner), 0x374) };
        assert!(REPLY.take().is_none(), "the page confirmation dialog did not open");
    }
}
