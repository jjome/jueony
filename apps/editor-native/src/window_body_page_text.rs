use super::*;
use crate::document_tabs::DocumentTabId;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct CapturedBodyPageText {
    tab: Option<DocumentTabId>,
    version: DocumentVersion,
    page: u32,
    len: usize,
}

enum PageTextPaste {
    Plain(jueony_editor_native::BodyPageTextCopyPreview),
    Weight((DocumentVersion, TextPosition), jueony_editor_native::BodyPageWeightCopyPreview),
}

impl PageTextPaste {
    fn text(&self) -> &str {
        match self {
            Self::Plain(approval) => approval.text(),
            Self::Weight(_, approval) => approval.text(),
        }
    }

    fn apply(self, preview: &mut Preview) -> std::result::Result<(), DocumentError> {
        match self {
            Self::Plain(approval) => preview.paste_reviewed_body_page_text(approval),
            Self::Weight(target, approval) => preview.paste_reviewed_body_page_weight(target, approval),
        }
    }
}

impl WindowState {
    pub(super) fn capture_body_page_text(&self, hwnd: HWND) {
        self.body_page_text.set(None);
        let captured = self.preview.borrow().capture_body_page_text_source();
        let Ok((version, page, len)) = captured else {
            return self.set_notice(hwnd, "지원되는 중간 쪽의 일반 본문에 선택 없이 캐럿을 놓으세요.");
        };
        self.body_page_text.set(Some(CapturedBodyPageText {
            tab: self.active_document_tab(), version, page, len,
        }));
        self.set_notice(hwnd, "쪽 본문을 기억했습니다. 같은 문서의 다른 문단에서 앱 전용 삽입 메뉴를 사용하세요.");
    }

    pub(super) fn paste_body_page_text(&self, hwnd: HWND, keep_weight: bool) {
        let Some(captured) = self.body_page_text.get() else {
            return self.set_notice(hwnd, "먼저 현재 쪽 본문을 기억하세요.");
        };
        if self.active_document_tab() != captured.tab {
            return self.set_notice(hwnd, "본문을 기억한 문서 탭에서만 삽입할 수 있습니다.");
        }
        if !self.preview.borrow().is_current_version(captured.version) {
            self.body_page_text.set(None);
            return self.set_notice(hwnd, "문서가 바뀌었습니다. 원본 쪽 본문을 다시 기억하세요.");
        }
        let reviewed = {
            let preview = self.preview.borrow();
            if keep_weight {
                preview.review_body_page_weight_paste(captured.version, captured.page, captured.len)
                    .map(|(target, approval)| PageTextPaste::Weight(target, approval))
            } else {
                preview.review_body_page_text_paste(captured.version, captured.page).map(PageTextPaste::Plain)
            }
        };
        let Ok(approval) = reviewed else {
            let notice = if keep_weight {
                "같은 문서의 다른 일반 문단에서만 사용할 수 있으며, 문단 스타일과 글꼴을 확인하고 보통·굵게만 유지할 수 있어야 합니다."
            } else {
                "표시한 쪽의 다른 일반 본문 문단에 선택 없이 캐럿을 놓으세요."
            };
            return self.set_notice(hwnd, notice);
        };
        let action = if keep_weight { "굵기를 유지해 삽입" } else { "삽입" };
        let prompt = format!("{}쪽의 다음 텍스트를 현재 캐럿에 {action}할까요?\n\n{}", captured.page + 1, approval.text());
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("기억한 쪽 본문 텍스트 삽입"), MB_YESNO | MB_DEFBUTTON2)
        };
        if answer != IDYES {
            return;
        }
        if self.active_document_tab() != captured.tab || self.body_page_text.get() != Some(captured) {
            return self.set_notice(hwnd, "확인한 복사 상태나 문서 탭이 바뀌어 삽입하지 않았습니다.");
        }
        let result = approval.apply(&mut self.preview.borrow_mut());
        if result.is_err() {
            return self.set_notice(hwnd, "확인한 캐럿·쪽·문서가 바뀌어 삽입하지 않았습니다.");
        }
        self.body_page_text.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::find_dialog::FindDirection;
    use jueony_editor_native::{CharacterFormat, DocumentFormat, FontSlant, FontWeight, FormatBodyText, Paragraph, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetMenu, GetMenuItemID, GetSubMenu, GetWindow, IDNO, SendMessageW,
    };

    #[derive(Clone, Copy)]
    enum Reply { Cancel, Approve, EditTarget, TryTab }

    #[test]
    fn native_page_text_menu_checks_tab_revision_cancel_and_undo() {
        on_test_desktop("PageTextCopy", |desktop| {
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

    fn place_caret(state: &WindowState, text: &str) -> DocumentVersion {
        let mut preview = state.preview.borrow_mut();
        preview.find_body(text, FindDirection::Forward).unwrap();
        preview.move_horizontal(Direction::Left, false);
        state.sync_active_tsf(&mut preview);
        preview.body_insertion().unwrap().0
    }

    fn exercise() {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        assert!(state.create_document_tab(hwnd, None));
        let source_tab = state.active_document_tab();
        let menu = unsafe { GetSubMenu(GetMenu(hwnd), 1) };
        for command in [MenuCommand::CaptureBodyPageText, MenuCommand::PasteBodyPageText, MenuCommand::PasteBodyPageWeight] {
            assert!((0..unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(menu)) })
                .any(|index| unsafe { GetMenuItemID(menu, index) } == command as u32));
        }

        let scratch = tempfile::tempdir().unwrap();
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞쪽복사본문뒤쪽",
        }).unwrap();
        for (paragraph, text) in ["앞쪽", "복사본문"].into_iter().enumerate() {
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
            let original = editor.open_file(source.clone()).unwrap();
            let reload = || {
                state.preview.borrow_mut().open_file(source.clone()).unwrap();
                let version = place_caret(state, "복사본문");
                dispatch(hwnd, MenuCommand::CaptureBodyPageText);
                assert_eq!(state.body_page_text.get().map(|capture| capture.version), Some(version));
                version
            };
            let before = reload();
            state.cycle_document_tab(hwnd, false);
            assert_ne!(state.active_document_tab(), source_tab);
            let other_before = state.preview.borrow().body_insertion().unwrap().0;
            dispatch(hwnd, MenuCommand::PasteBodyPageText);
            assert!(state.preview.borrow().is_current_version(other_before));
            state.cycle_document_tab(hwnd, false);
            assert_eq!(state.active_document_tab(), source_tab);

            place_caret(state, "뒤쪽");
            answer(hwnd, Reply::Cancel);
            assert!(state.preview.borrow().is_current_version(before));
            answer(hwnd, Reply::TryTab);
            assert_eq!(state.active_document_tab(), source_tab);
            assert!(state.preview.borrow().is_current_version(before));
            answer(hwnd, Reply::EditTarget);
            let edited = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(edited.revision, before.revision + 1);
            dispatch(hwnd, MenuCommand::PasteBodyPageText);
            assert!(state.preview.borrow().is_current_version(edited));
            assert!(state.body_page_text.get().is_none());

            reload();
            state.preview.borrow_mut().open_file(source.clone()).unwrap();
            let replacement = place_caret(state, "뒤쪽");
            dispatch(hwnd, MenuCommand::PasteBodyPageText);
            assert!(state.preview.borrow().is_current_version(replacement));
            assert!(state.body_page_text.get().is_none());

            let before = reload();
            place_caret(state, "뒤쪽");
            answer(hwnd, Reply::Approve);
            let applied = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(applied.revision, before.revision + 1);
            assert!(state.body_page_text.get().is_none());
            let output = scratch.path().join(format!("copied.{suffix}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            for (index, expected) in ["앞쪽", "복사본문", "복사본문뒤쪽"].into_iter().enumerate() {
                assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index }).unwrap(), expected);
            }
            assert_eq!(editor.page_layout(reopened, 0..3).unwrap().total_pages, 3);
            assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), editor.section_page_setup(original, 0).unwrap());
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                let version = preview.body_insertion().unwrap().0;
                preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
            };
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(original, format).unwrap());
            assert_eq!(std::fs::read(source).unwrap(), bytes);

            let origin = Paragraph { section: 0, index: 1 };
            let weight = editor.set_body_character_format(FormatBodyText {
                version: original,
                range: jueony_editor_native::TextRange { paragraph: origin, bytes: "복사".len().."복사본문".len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let weight_path = scratch.path().join(format!("weight.{suffix}"));
            let weight_bytes = editor.encode_document(weight, format).unwrap();
            std::fs::write(&weight_path, &weight_bytes).unwrap();
            let weight_original = editor.open_file(weight_path.clone()).unwrap();
            let reload_weight = |path: &std::path::Path| {
                state.preview.borrow_mut().open_file(path.to_owned()).unwrap();
                let version = place_caret(state, "복사본문");
                dispatch(hwnd, MenuCommand::CaptureBodyPageText);
                assert_eq!(state.body_page_text.get().map(|capture| capture.version), Some(version));
                place_caret(state, "뒤쪽");
                version
            };
            let command = MenuCommand::PasteBodyPageWeight;
            let before = reload_weight(&weight_path);
            answer_for(hwnd, Reply::Cancel, command);
            assert!(state.preview.borrow().is_current_version(before));
            answer_for(hwnd, Reply::EditTarget, command);
            let edited = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(edited.revision, before.revision + 1);
            dispatch(hwnd, command);
            assert!(state.preview.borrow().is_current_version(edited));

            let unsupported_draft = editor.open_document(&weight_bytes).unwrap();
            let unsupported = editor.set_body_character_format(FormatBodyText {
                version: unsupported_draft,
                range: jueony_editor_native::TextRange { paragraph: origin, bytes: 0.."복사".len() },
                format: CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
            }).unwrap();
            let unsupported_path = scratch.path().join(format!("italic.{suffix}"));
            std::fs::write(&unsupported_path, editor.encode_document(unsupported, format).unwrap()).unwrap();
            let before = reload_weight(&unsupported_path);
            dispatch(hwnd, command);
            assert!(state.preview.borrow().is_current_version(before));

            let before = reload_weight(&weight_path);
            answer_for(hwnd, Reply::Approve, command);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, before.revision + 1);
            let output = scratch.path().join(format!("weighted-copy.{suffix}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            let destination = Paragraph { section: 0, index: 2 };
            assert_eq!(editor.paragraph(reopened, destination).unwrap(), "복사본문뒤쪽");
            for (prefix, expected) in [("", FontWeight::Regular), ("복사", FontWeight::Bold), ("복사본문", FontWeight::Regular)] {
                let at = TextPosition { paragraph: destination, byte: prefix.len() };
                assert_eq!(editor.body_character_format_at(reopened, at).unwrap().weight, expected);
            }
            let weight_before = editor.page_layout(weight_original, 0..3).unwrap();
            let after = editor.page_layout(reopened, 0..3).unwrap();
            assert_eq!(after.total_pages, 3);
            assert_eq!(&after.pages[..2], &weight_before.pages[..2]);
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                let version = preview.body_insertion().unwrap().0;
                preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
            };
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(weight_original, format).unwrap());
            assert_eq!(std::fs::read(weight_path).unwrap(), weight_bytes);
        }
    }

    fn dispatch(owner: HWND, command: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    }

    fn answer(owner: HWND, reply: Reply) {
        answer_for(owner, reply, MenuCommand::PasteBodyPageText);
    }

    fn answer_for(owner: HWND, reply: Reply, command: MenuCommand) {
        thread_local! { static REPLY: Cell<Option<Reply>> = const { Cell::new(None) }; }
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some(reply) = REPLY.get() else { return };
            let id = if matches!(reply, Reply::Cancel | Reply::TryTab) { IDNO } else { IDYES };
            let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id.0) }) else { return };
            let Some(state) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }) else { return };
            match reply {
                Reply::EditTarget => { state.preview.borrow_mut().committed_unit('x' as u16); }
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
        assert_ne!(unsafe { SetTimer(Some(owner), 0x375, 30, Some(respond)) }, 0);
        dispatch(owner, command);
        let _ = unsafe { KillTimer(Some(owner), 0x375) };
        assert!(REPLY.take().is_none(), "the page text confirmation did not open");
    }
}
