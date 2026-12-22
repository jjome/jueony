use super::*;
use jueony_editor_native::PageHideFlags;

impl WindowState {
    pub(super) fn capture_agent_page_hide_request(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::agent_review::PageHideTarget>, &'static str>
    {
        let (version, plan) = self.preview.borrow().capture_page_hide()
            .map_err(|_| "지원되는 HWPX의 중간 쪽 본문에 선택 없이 캐럿을 놓으세요.")?;
        let owner = self.preview.borrow().story_view_owner();
        let tab = self.active_document_tab().map(|id| id.get());
        let before = plan.flags();
        let value = [before.header, before.footer, before.master_page, before.border, before.fill, before.page_number]
            .map(|hidden| u8::from(hidden).to_string()).join(", ");
        let label = format!("{}쪽 · 머리말, 꼬리말, 바탕쪽, 테두리, 채우기, 쪽 번호 (0 표시, 1 감추기)", plan.page() + 1);
        let Some(input) = crate::story_dialog::edit_single_line(hwnd, "쪽 감추기 제안 설정 (HWPX)", &label, &value)
            .map_err(|_| "쪽 감추기 제안 설정 창을 열 수 없습니다.")? else { return Ok(None) };
        let flags = parse_flags(&input).ok_or("0 또는 1로 된 설정 여섯 개를 쉼표로 구분해 입력하세요.")?;
        if flags == before { return Err("변경할 쪽 감추기 설정을 입력하세요."); }
        let target = crate::agent_review::PageHideTarget { owner, tab, version, plan, flags };
        self.preview.borrow().check_agent_page_hide(self.active_document_tab().map(|id| id.get()), &target)
            .map_err(|_| "확인한 쪽이나 문서가 바뀌었습니다.")?;
        Ok(Some(target))
    }
    pub(super) fn change_page_hide(&self, hwnd: HWND) {
        let captured = self.preview.borrow().capture_page_hide();
        let Ok((version, plan)) = captured else {
            // Any other page keeps the choice in the caret's paragraph, as Hangul 2024 does (12-22).
            let now = self.preview.borrow().caret_page_hide();
            let tab = self.active_document_tab();
            // Hangul's order: 머리말, 꼬리말, 쪽 번호, 쪽 테두리, 쪽 배경, 바탕쪽.
            let start = now.map_or([false; 6], |[header, footer, master, border, fill, number]| [header, footer, number, border, fill, master]);
            let chosen = crate::page_hide_dialog::choose_hidden(hwnd, start);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let Some([header, footer, number, border, fill, master]) = chosen else { return };
            if now.is_none() {
                if chosen != Some([false; 6]) {
                    self.set_notice(hwnd, "감추기는 본문에 선택 없이 커서를 놓고 설정하세요.");
                }
                return;
            }
            if self.active_document_tab() != tab {
                return self.set_notice(hwnd, "확인한 문서 탭이 바뀌어 적용하지 않았습니다.");
            }
            let applied = self.preview.borrow_mut().set_caret_page_hide([header, footer, master, border, fill, number]);
            match applied {
                Ok(true) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Ok(false) => {}
                Err(_) => self.set_notice(hwnd, "보호된 문서이거나 문서가 바뀌어 감추기를 적용하지 않았습니다."),
            }
            return;
        };
        let tab = self.active_document_tab();
        let flags = plan.flags();
        // Hangul's order: 머리말, 꼬리말, 쪽 번호, 쪽 테두리, 쪽 배경, 바탕쪽.
        let start = [flags.header, flags.footer, flags.page_number, flags.border, flags.fill, flags.master_page];
        let chosen = crate::page_hide_dialog::choose_hidden(hwnd, start);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some([header, footer, page_number, border, fill, master_page]) = chosen else { return };
        let flags = PageHideFlags { header, footer, master_page, border, fill, page_number };
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, "확인한 문서 탭이 바뀌어 적용하지 않았습니다.");
        }
        let applied = self.preview.borrow_mut().apply_page_hide(version, plan, flags);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "확인한 쪽이나 문서가 바뀌었거나 기존 내용을 보존할 수 없어 적용하지 않았습니다."),
        }
    }
}

fn parse_flags(input: &str) -> Option<PageHideFlags> {
    let values = input.split(',').map(str::trim).collect::<Vec<_>>();
    let [header, footer, master_page, border, fill, page_number] = values.as_slice() else { return None };
    let hide = |value: &str| match value { "0" => Some(false), "1" => Some(true), _ => None };
    Some(PageHideFlags {
        header: hide(header)?, footer: hide(footer)?, master_page: hide(master_page)?,
        border: hide(border)?, fill: hide(fill)?, page_number: hide(page_number)?,
    })
}


#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "page_hide_wire_test_protocol.rs"]
mod page_hide_wire_test_protocol;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::find_dialog::FindDirection;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetWindow, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW,
    };

    #[derive(Clone, Copy)]
    enum Reply { Cancel, BadInput, Approve, ChangePage, Edit }

    #[test]
    fn native_page_hide_menu_uses_current_hwpx_page() {
        on_test_desktop("PageHide", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(|| exercise(false));
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    #[test]
    fn synthetic_agent_page_hide_requires_current_local_approval() {
        on_test_desktop("AgentPageHide", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(|| exercise(true));
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    const RESPONSE: &str = r#"[{"name":"set_page_hide","arguments":{"slot":0}}]"#;

    struct CapturedPage {
        flags: PageHideFlags,
        window: *const WindowState,
        tab: Option<crate::document_tabs::DocumentTabId>,
        version: jueony_editor_native::DocumentVersion,
        plan: jueony_editor_native::PageHidePreview,
    }

    impl CapturedPage {
        fn capture(state: &WindowState, flags: PageHideFlags) -> Self {
            let (version, plan) = state.preview.borrow().capture_page_hide().unwrap();
            Self { flags, window: std::ptr::from_ref(state), tab: state.active_document_tab(), version, plan }
        }

        fn review(self, state: &WindowState, response: Option<&str>)
            -> Option<(crate::agent_review::AgentReviewText, PendingPageHide)>
        {
            if !page_hide_wire_test_protocol::accepts_slot_zero(response?) {
                return None;
            }
            let flags = self.flags;
            let (version, current) = state.preview.borrow().capture_page_hide().ok()?;
            if version != self.version || current.page() != self.plan.page()
                || !std::ptr::eq(self.window, state) || state.active_document_tab() != self.tab
            {
                return None;
            }
            let describe = |flags: PageHideFlags| format!(
                "{}쪽 · 머리말 {}, 꼬리말 {}, 바탕쪽 {}, 테두리 {}, 채우기 {}, 쪽 번호 {}",
                current.page() + 1, flags.header, flags.footer, flags.master_page,
                flags.border, flags.fill, flags.page_number,
            );
            let review = crate::agent_review::AgentReviewText {
                before: describe(self.plan.flags()), after: describe(flags), changed: 1,
            };
            Some((review, PendingPageHide(self, flags)))
        }
    }

    struct PendingPageHide(CapturedPage, PageHideFlags);
    struct ApprovedPageHide(PendingPageHide);

    impl PendingPageHide {
        fn approve(self, confirmed: bool) -> Option<ApprovedPageHide> {
            confirmed.then_some(ApprovedPageHide(self))
        }
    }

    impl ApprovedPageHide {
        fn apply(self, state: &WindowState) -> std::result::Result<bool, jueony_editor_native::DocumentError> {
            let PendingPageHide(captured, flags) = self.0;
            if !std::ptr::eq(captured.window, state) || state.active_document_tab() != captured.tab {
                return Err(jueony_editor_native::DocumentError::StaleVersion);
            }
            state.preview.borrow_mut().apply_page_hide(captured.version, captured.plan, flags)
        }
    }

    fn exercise(agent: bool) {

        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("source.hwpx");
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞쪽가운데뒤쪽",
        }).unwrap();
        for (paragraph, text) in ["앞쪽", "가운데"].into_iter().enumerate() {
            fixture.insert_page_break(rhwp_wrap::TextPosition {
                paragraph: BodyParagraph { paragraph, ..first }, byte: text.len(),
            }).unwrap();
        }
        let bytes = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let select = || {
            let mut preview = state.preview.borrow_mut();
            preview.open_file(path.clone()).unwrap();
            preview.find_body("가운데", FindDirection::Forward).unwrap();
            preview.move_horizontal(Direction::Left, false);
            state.sync_active_tsf(&mut preview);
            preview.capture_page_hide().unwrap().0
        };
        let expected = PageHideFlags { header: true, master_page: true, fill: true, ..Default::default() };
        let version = if agent {
            state.enable_document_tabs(hwnd).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let base = select();
            assert!(CapturedPage::capture(state, expected).review(state, None).is_none());
            for invalid in [
                r#"[]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":1}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":"0"}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0.0}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0,"slot":0}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0,"page":1,"row":2}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0,"hideFooter":true}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0,"flags":[false,false,false,false,false,false]}}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0},"document":"other.hwpx"}]"#,
                r#"[{"name":"set_page_hide","arguments":{"slot":0}},{"name":"set_page_hide","arguments":{"slot":0}}]"#,
                r#"[{"name":"split_primary_merged_cell","arguments":{"slot":0}}]"#,
            ] {
                assert!(CapturedPage::capture(state, expected).review(state, Some(invalid)).is_none(), "{invalid}");
                assert!(state.preview.borrow().is_current_version(base));
            }
            let review = |state: &WindowState| CapturedPage::capture(state, expected).review(state, Some(RESPONSE)).unwrap();
            let (text, pending) = review(state);
            assert_eq!(text.changed, 1);
            assert_eq!(text.before, "2쪽 · 머리말 false, 꼬리말 false, 바탕쪽 false, 테두리 false, 채우기 false, 쪽 번호 false");
            assert_eq!(text.after, "2쪽 · 머리말 true, 꼬리말 false, 바탕쪽 true, 테두리 false, 채우기 true, 쪽 번호 false");
            assert!(pending.approve(false).is_none());
            assert!(state.preview.borrow().is_current_version(base));

            let mut foreign = jueony_editor_native::open();
            let foreign_version = foreign.open_file(path.clone()).unwrap();
            let CapturedPage { plan, .. } = CapturedPage::capture(state, expected);
            assert_eq!(foreign.set_page_hide_flags(foreign_version, 1, plan, expected),
                Err(jueony_editor_native::DocumentError::StaleVersion));
            let approved = review(state).1.approve(true).unwrap();
            assert!(state.create_document_tab(hwnd, None));
            assert_eq!(approved.apply(state), Err(jueony_editor_native::DocumentError::StaleVersion));
            state.cycle_document_tab(hwnd, false);
            select();

            let response_pending = CapturedPage::capture(state, expected);
            let approved = review(state).1.approve(true).unwrap();
            state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap();
            assert!(response_pending.review(state, Some(RESPONSE)).is_none());
            assert!(approved.apply(state).is_err());
            select();

            let response_pending = CapturedPage::capture(state, expected);
            let approved = review(state).1.approve(true).unwrap();
            state.preview.borrow_mut().committed_unit('x' as u16);
            assert!(response_pending.review(state, Some(RESPONSE)).is_none());
            assert_eq!(approved.apply(state), Err(jueony_editor_native::DocumentError::StaleVersion));
            assert_eq!(state.preview.borrow().capture_page_hide().unwrap().1.flags(), PageHideFlags::default());

            let approved = review(state).1.approve(true).unwrap();
            let response_pending = CapturedPage::capture(state, expected);
            let version = select();
            assert!(response_pending.review(state, Some(RESPONSE)).is_none());
            assert_eq!(approved.apply(state), Err(jueony_editor_native::DocumentError::StaleVersion));
            assert_eq!(review(state).1.approve(true).unwrap().apply(state), Ok(true));
            version
        } else {
            let version = select();
            for reply in [Reply::Cancel, Reply::BadInput, Reply::ChangePage] {
                answer(hwnd, reply);
                assert!(state.preview.borrow().is_current_version(version));
            }
            let version = select();
            answer(hwnd, Reply::Edit);
            assert!(!state.preview.borrow().is_current_version(version));
            assert_eq!(state.preview.borrow().capture_page_hide().unwrap().1.flags(), PageHideFlags::default());

            let version = select();
            answer(hwnd, Reply::Approve);
            version
        };
        let edited = state.preview.borrow().text_snapshot().unwrap().version;
        assert_eq!(edited.revision, version.revision + 1);
        let live = state.preview.borrow().capture_page_hide().unwrap().1;
        assert_eq!(live.flags(), expected);
        let copy = scratch.path().join("copy.hwpx");
        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
        let mut editor = jueony_editor_native::open();
        let original = editor.open_file(path.clone()).unwrap();
        let reopened = editor.open_file(copy).unwrap();
        assert_eq!(editor.preview_page_hide(reopened, 1).unwrap().flags(), expected);
        assert_eq!(editor.page_layout(original, 0..3), editor.page_layout(reopened, 0..3));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        dispatch(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().capture_page_hide().unwrap().1.flags(), PageHideFlags::default());
    }

    fn dispatch(owner: HWND, command: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    }

    fn answer(owner: HWND, reply: Reply) {
        thread_local! { static REPLY: Cell<Option<Reply>> = const { Cell::new(None) }; }
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some(reply) = REPLY.take() else { return };
            let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
            match reply {
                Reply::ChangePage => { let _ = state.preview.borrow_mut().browse_page(PageDirection::Next); }
                Reply::Edit => { state.preview.borrow_mut().committed_unit('x' as u16); }
                _ => {}
            }
            let button = if matches!(reply, Reply::Cancel) {
                IDCANCEL
            } else {
                let text = if matches!(reply, Reply::BadInput) { w!("1, 0, 2") } else { w!("1, 0, 1, 0, 1, 0") };
                unsafe { SetDlgItemTextW(dialog, 610, text) }.map_or(IDCANCEL, |_| IDOK)
            };
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
            }
        }
        REPLY.set(Some(reply));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x381, 30, Some(respond)) }, 0);
        dispatch(owner, MenuCommand::HideBodyPage);
        let _ = unsafe { KillTimer(Some(owner), 0x381) };
        assert!(REPLY.take().is_none(), "the page hide dialog did not open");
    }
}
