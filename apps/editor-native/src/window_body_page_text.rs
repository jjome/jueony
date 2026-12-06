use super::*;
use crate::document_tabs::DocumentTabId;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CapturedBodyPageText {
    tab: Option<DocumentTabId>,
    version: DocumentVersion,
    page: u32,
    len: usize,
    paper_only: bool,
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
        let (captured, paper_only) = {
            let preview = self.preview.borrow();
            match preview.capture_body_page_text_source() {
                Ok(captured) => (Ok(captured), false),
                Err(_) => (preview.capture_body_page_paper_source(), true),
            }
        };
        let Ok((version, page, len)) = captured else {
            return self.set_notice(hwnd, "지원되는 중간 쪽의 일반 본문에 선택 없이 캐럿을 놓으세요.");
        };
        self.body_page_text.set(Some(CapturedBodyPageText {
            tab: self.active_document_tab(), version, page, len, paper_only,
        }));
        if paper_only {
            return self.set_notice(hwnd, "첫 쪽 또는 마지막 쪽 본문을 기억했습니다. 다른 탭에서 원본 용지 유지 붙이기를 사용하세요.");
        }
        self.set_notice(hwnd, "쪽 본문을 기억했습니다. 같은 탭에서는 텍스트를, 다른 탭에서는 원본 용지를 유지해 붙일 수 있습니다.");
    }

    pub(super) fn paste_body_page_paper(&self, hwnd: HWND) {
        let Some(captured) = self.body_page_text.get() else {
            return self.set_notice(hwnd, "먼저 현재 쪽 본문을 앱 전용으로 복사하세요.");
        };
        let (Some(source_tab), Some(target_tab)) = (captured.tab, self.active_document_tab()) else {
            return self.set_notice(hwnd, "원본과 대상 문서를 서로 다른 탭에 여세요.");
        };
        if source_tab == target_tab {
            return self.set_notice(hwnd, "다른 문서의 첫 쪽, 중간 쪽 또는 마지막 쪽 뒤에 원본 용지를 유지해 붙일 수 있습니다.");
        }
        let review = (|| {
            let tabs = self.tabs.borrow();
            let session = &tabs.as_ref().ok_or(DocumentError::StaleVersion)?.session;
            let origin = session.parked_preview(source_tab).ok_or(DocumentError::StaleVersion)?;
            let label = |id| session.entries().iter().find(|entry| entry.id == id)
                .map(|entry| entry.label.clone()).ok_or(DocumentError::StaleVersion);
            let (target, approval) = self.preview.borrow()
                .review_parked_body_page_paper_paste(origin, captured.version, captured.page)?;
            Ok::<_, DocumentError>((label(source_tab)?, label(target_tab)?, target, approval))
        })();
        let Ok((source_label, target_label, target, approval)) = review else {
            return self.set_notice(hwnd, "원본 복사 상태를 확인하고 같은 형식의 다른 용지 문서에서 첫 쪽, 중간 쪽 또는 마지막 쪽의 일반 본문에 캐럿을 놓으세요.");
        };
        let action = if approval.restores_target_paper() {
            "원본 용지로 새 구역을 만들고 뒤쪽 본문에는 대상 용지를 유지할까요?"
        } else {
            "문서 끝에 원본 용지로 새 구역을 하나 추가할까요?"
        };
        let prompt = format!(
            "원본: {source_label} ({}쪽)\n대상: {target_label} ({}쪽 뒤)\n\n{action}\n\n{}",
            captured.page + 1, approval.target().1 + 1, approval.source_text(),
        );
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("원본 용지 유지 붙이기"), MB_YESNO | MB_DEFBUTTON2)
        };
        if answer != IDYES {
            return;
        }
        if self.active_document_tab() != Some(target_tab) || self.body_page_text.get() != Some(captured) {
            return self.set_notice(hwnd, "확인한 복사 상태나 대상 탭이 바뀌었습니다.");
        }
        let result = (|| {
            let tabs = self.tabs.borrow();
            let origin = tabs.as_ref().and_then(|tabs| tabs.session.parked_preview(source_tab))
                .ok_or(DocumentError::StaleVersion)?;
            self.preview.borrow_mut().apply_parked_body_page_paper_paste(origin, captured.version, target, approval)
        })();
        if result.is_err() {
            return self.set_notice(hwnd, "확인한 원본 또는 대상이 바뀌었거나 새 쪽을 검증할 수 없습니다.");
        }
        self.body_page_text.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    fn paste_parked_body_page_weight(&self, hwnd: HWND, captured: CapturedBodyPageText) {
        let (Some(source_tab), Some(target_tab)) = (captured.tab, self.active_document_tab()) else {
            return self.set_notice(hwnd, "원본과 대상 문서를 이 창의 두 탭에 여세요.");
        };
        let review = (|| {
            let tabs = self.tabs.borrow();
            let session = &tabs.as_ref().ok_or(DocumentError::StaleVersion)?.session;
            let source = session.parked_preview(source_tab).ok_or(DocumentError::StaleVersion)?;
            let label = |id| session.entries().iter().find(|entry| entry.id == id)
                .map(|entry| entry.label.clone()).ok_or(DocumentError::StaleVersion);
            let (target, approval) = self.preview.borrow()
                .review_parked_body_page_weight(source, captured.version, captured.page, captured.len)?;
            Ok::<_, DocumentError>((label(source_tab)?, label(target_tab)?, target, approval))
        })();
        let Ok((source_label, target_label, target, approval)) = review else {
            return self.set_notice(hwnd, "원본과 대상이 같은 형식이고 본문 서식과 글꼴 정의가 일치하는지 확인하세요.");
        };
        let prompt = format!(
            "원본: {source_label} ({}쪽)\n대상: {target_label}\n\n다음 본문을 현재 캐럿에 보통·굵게를 유지해 삽입할까요?\n\n{}",
            captured.page + 1, approval.text(),
        );
        let prompt: Vec<_> = prompt.encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("기억한 쪽 본문 텍스트 삽입"), MB_YESNO | MB_DEFBUTTON2) } != IDYES {
            return;
        }
        if self.active_document_tab() != Some(target_tab) || self.body_page_text.get() != Some(captured) {
            return self.set_notice(hwnd, "확인한 복사 상태나 대상 탭이 바뀌었습니다.");
        }
        let result = (|| {
            let tabs = self.tabs.borrow();
            let source = tabs.as_ref().and_then(|tabs| tabs.session.parked_preview(source_tab))
                .ok_or(DocumentError::StaleVersion)?;
            self.preview.borrow_mut().apply_parked_body_page_weight(source, captured.version, target, approval)
        })();
        if result.is_err() {
            return self.set_notice(hwnd, "확인한 원본·대상·캐럿 또는 서식이 바뀌었습니다.");
        }
        self.body_page_text.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    pub(super) fn paste_body_page_text(&self, hwnd: HWND, keep_weight: bool) {
        let Some(captured) = self.body_page_text.get() else {
            return self.set_notice(hwnd, "먼저 현재 쪽 본문을 기억하세요.");
        };
        if captured.paper_only {
            return self.set_notice(hwnd, "이 쪽은 다른 탭의 원본 용지 유지 붙이기에서 사용할 수 있습니다.");
        }
        if self.active_document_tab() != captured.tab {
            if keep_weight {
                return self.paste_parked_body_page_weight(hwnd, captured);
            }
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
    use jueony_editor_native::{CharacterFormat, DocumentFormat, FontSlant, FontWeight, FormatBodyText, PageLength, Paragraph, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetMenuItemID, GetSubMenu, GetWindow, GetWindowTextW, IDNO,
        PM_REMOVE, PeekMessageW, SendMessageW, WM_QUIT,
    };

    #[derive(Clone, Copy, Debug)]
    enum Reply { Cancel, Approve, EditTarget, TryTab, MoveCaret, MovePage, ChangeTab, ChangeWorkspace, ReplaceSource }

    thread_local! {
        static WORKSPACE_DURING_REVIEW: RefCell<Option<(PathBuf, WorkspaceId)>> = const { RefCell::new(None) };
        static SOURCE_DURING_REVIEW: RefCell<Option<(PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
    }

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

    #[test]
    fn native_rowless_hwpx_png_page_cross_tab_menu() {
        on_test_desktop("RowlessPngPage", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(exercise_rowless_hwpx);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    #[test]
    fn original_paper_paste_menu_binds_two_open_tabs() {
        on_test_desktop("OriginalPaperPaste", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(exercise_original_paper);
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    fn exercise_original_paper() {
        let scratch = tempfile::tempdir().unwrap();
        let fixture = |texts: [&str; 3]| {
            let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 0 };
            document.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph, bytes: 0..0 }, replacement: &texts.concat(),
            }).unwrap();
            for (paragraph, text) in texts[..2].iter().enumerate() {
                document.insert_page_break(rhwp_wrap::TextPosition {
                    paragraph: BodyParagraph { section: 0, paragraph }, byte: text.len(),
                }).unwrap();
            }
            document
        };
        let source = fixture(["원본첫", "복사본문", "원본끝"]);
        let mut target = fixture(["대상첫", "대상가운데", "대상끝"]);
        let mut paper = target.section_page_setup(0).unwrap();
        paper.orientation = rhwp_wrap::PageOrientation::Landscape;
        paper.paper_height = rhwp_wrap::PageLength(paper.paper_height.0 + 8_000);
        paper.margins.left = rhwp_wrap::PageLength(paper.margins.left.0 + 1500);
        paper.margins.top = rhwp_wrap::PageLength(paper.margins.top.0 + 900);
        target.set_section_page_setup(0, paper).unwrap();

        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let edit = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
        let command = MenuCommand::PasteBodyPagePaper;
        assert_eq!(command as u32, 1668);
        assert!((0..unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(edit)) })
            .any(|index| unsafe { GetMenuItemID(edit, index) } == command as u32));

        let source_tab = state.active_document_tab();
        assert!(state.create_document_tab(hwnd, None));
        let target_tab = state.active_document_tab();
        assert_ne!(target_tab, source_tab);
        state.cycle_document_tab(hwnd, false);

        for (wire, format, ext) in [
            (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
            (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
        ] {
            let source_path = scratch.path().join(format!("source.{ext}"));
            let target_path = scratch.path().join(format!("target.{ext}"));
            let source_bytes = source.encode(wire).unwrap();
            let target_bytes = target.encode(wire).unwrap();
            std::fs::write(&source_path, &source_bytes).unwrap();
            std::fs::write(&target_path, &target_bytes).unwrap();
            state.preview.borrow_mut().open_file(source_path.clone()).unwrap();
            let source_version = place_caret(state, "복사본문");

            assert_eq!(state.active_document_tab(), source_tab);
            dispatch(hwnd, MenuCommand::CaptureBodyPageText);
            assert_eq!(state.body_page_text.get().map(|capture| capture.version), Some(source_version));

            state.cycle_document_tab(hwnd, false);
            assert_eq!(state.active_document_tab(), target_tab);
            state.preview.borrow_mut().open_file(target_path.clone()).unwrap();
            let before = place_caret(state, "대상가운데");
            answer_paper(state, hwnd, format, Reply::Cancel, before, 1);
            assert!(state.preview.borrow().is_current_version(before));
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            answer_paper(state, hwnd, format, Reply::MoveCaret, before, 1);
            assert!(state.preview.borrow().is_current_version(before));
            place_caret(state, "대상가운데");
            answer_paper(state, hwnd, format, Reply::MovePage, before, 1);
            assert!(state.preview.borrow().is_current_version(before));
            assert_eq!(state.preview.borrow().page().unwrap().index, 0);
            place_caret(state, "대상가운데");
            answer_paper(state, hwnd, format, Reply::ChangeTab, before, 1);
            assert_eq!(state.active_document_tab(), source_tab);
            assert!(state.preview.borrow().is_current_version(source_version));
            state.cycle_document_tab(hwnd, false);
            assert_eq!(state.active_document_tab(), target_tab);
            assert!(state.preview.borrow().is_current_version(before));

            place_caret(state, "대상가운데");
            answer_paper(state, hwnd, format, Reply::Approve, before, 1);
            let applied = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(applied.revision, before.revision + 1);
            let output = scratch.path().join(format!("paper.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut editor = open();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..4).unwrap().total_pages, 4);
            let original_source = editor.open_file(source_path.clone()).unwrap();
            let pristine = editor.open_file(target_path.clone()).unwrap();
            assert_eq!(editor.section_page_setup(reopened, 1), editor.section_page_setup(original_source, 0));
            for section in [0, 2] {
                assert_eq!(editor.section_page_setup(reopened, section), editor.section_page_setup(pristine, 0));
            }
            assert_eq!(editor.paragraph(reopened, Paragraph { section: 1, index: 0 }).unwrap(), "복사본문");
            assert_eq!(editor.paragraph(reopened, Paragraph { section: 2, index: 0 }).unwrap(), "대상끝");
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                let version = preview.page_with_version().unwrap().0;
                preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
            };
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(pristine, format).unwrap());
            let undone = state.preview.borrow().page_with_version().unwrap().0;
            dispatch(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(undone));
            assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
            assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes);

            state.cycle_document_tab(hwnd, false);
            assert_eq!(state.active_document_tab(), source_tab);
            for (page, target_text, source_text) in [(0, "대상첫", "원본첫"), (2, "대상끝", "원본끝")] {
                place_caret(state, source_text);
                dispatch(hwnd, MenuCommand::CaptureBodyPageText);
                assert!(state.body_page_text.get().is_some_and(|captured| captured.paper_only && captured.page == page));
                state.cycle_document_tab(hwnd, false);
                assert_eq!(state.active_document_tab(), target_tab);
                let before = place_caret(state, target_text);
                answer_paper(state, hwnd, format, Reply::Approve, before, page);
                assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, before.revision + 1);
                let output = scratch.path().join(format!("paper-edge-{page}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.page_layout(reopened, 0..4).unwrap().total_pages, 4);
                assert_eq!(editor.section_page_setup(reopened, 0), editor.section_page_setup(pristine, 0));
                assert_eq!(editor.section_page_setup(reopened, 1), editor.section_page_setup(original_source, 0));
                if page == 0 {
                    assert_eq!(editor.section_page_setup(reopened, 2), editor.section_page_setup(pristine, 0));
                    assert_eq!(editor.paragraph(reopened, Paragraph { section: 2, index: 0 }).unwrap(), "대상가운데");
                } else {
                    assert!(editor.section_page_setup(reopened, 2).is_err());
                    assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 2 }).unwrap(), "대상끝");
                }
                assert_eq!(editor.paragraph(reopened, Paragraph { section: 1, index: 0 }).unwrap(), source_text);
                dispatch(hwnd, MenuCommand::Undo);
                let restored = {
                    let preview = state.preview.borrow();
                    let version = preview.page_with_version().unwrap().0;
                    preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
                };
                assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(pristine, format).unwrap());
                assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
                assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes);
                state.cycle_document_tab(hwnd, false);
                assert_eq!(state.active_document_tab(), source_tab);
            }
        }

        // Keep one owner HWND across formats so WM_DESTROY cannot end the next modal. Dropping the
        // owner returns to this caller without posting WM_QUIT (see
        // `partial_window_startup_releases_owned_menu_without_posting_quit`), so no quit may leak
        // into the next test on this thread.
        drop(window);
        let mut quit = MSG::default();
        assert!(!unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());
    }

    fn answer_paper(
        state: &WindowState, hwnd: HWND, format: DocumentFormat, reply: Reply,
        target: DocumentVersion, target_page: u32,
    ) {
        let source = state.body_page_text.get().expect("captured source clipboard");
        {
            let tabs = state.tabs.borrow();
            let source_tab = source.tab.expect("captured source tab");
            let target_tab = tabs.as_ref().unwrap().session.active();
            let origin = tabs.as_ref().unwrap().session.parked_preview(source_tab)
                .expect("captured source tab is parked");
            let preview = state.preview.borrow();
            eprintln!(
                "G061 {format:?} {reply:?}: source={source:?}, target_tab={target_tab:?}, display={:?}, body_caret={:?}",
                preview.page().map(|page| page.index), preview.body_insertion(),
            );
            assert_ne!(source_tab, target_tab);
            assert_eq!(
                if source.paper_only {
                    origin.capture_body_page_paper_source()
                } else {
                    origin.capture_body_page_text_source()
                },
                Ok((source.version, source.page, source.len)),
                "{format:?} {reply:?}: source version, display, and complete body ownership",
            );
            assert_eq!(preview.page().map(|page| page.index), Some(target_page));
            let (insertion, approval) = preview
                .review_parked_body_page_paper_paste(origin, source.version, source.page)
                .unwrap_or_else(|error| panic!("{format:?} {reply:?}: target display/caret or paper preflight: {error:?}"));
            assert_eq!(insertion.0, target);
            assert_eq!(insertion.1.paragraph, Paragraph { section: 0, index: target_page as usize });
            assert_eq!(approval.target(), (target, target_page));
            assert_eq!(approval.restores_target_paper(), target_page < 2);
        }
        answer_for(hwnd, reply, MenuCommand::PasteBodyPagePaper);
    }

    #[test]
    fn native_cross_tab_body_page_weight_checks_definitions_and_source() {
        super::super::window_tabs_test::on_worker_desktop(
            "native_cross_tab_body_page_weight_checks_definitions_and_source", exercise_cross_tab_weight,
        );
    }

    fn exercise_cross_tab_weight() {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let mut editor = open();
        let fixture = |text: &str, split: bool| {
            let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 0 };
            document.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
            if split {
                for (index, length) in ["처음".len(), "가나다".len()].into_iter().enumerate() {
                    document.insert_page_break(rhwp_wrap::TextPosition {
                        paragraph: BodyParagraph { paragraph: index, ..paragraph }, byte: length,
                    }).unwrap();
                }
            }
            document
        };
        let origin = Paragraph { section: 0, index: 1 };
        let destination = Paragraph { section: 0, index: 0 };
        for (wire, format, ext) in [
            (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
            (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
        ] {
            let source = editor.open_document(&fixture("처음가나다끝", true).encode(wire).unwrap()).unwrap();
            let source = editor.set_body_character_format(FormatBodyText {
                version: source,
                range: jueony_editor_native::TextRange { paragraph: origin, bytes: "가".len().."가나".len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let source_bytes = editor.encode_document(source, format).unwrap();
            let target_bytes = if format == DocumentFormat::Hwpx {
                rewrite_weight_part(&source_bytes, "Contents/section0.xml", ">처음</hp:t>", ">앞뒤</hp:t>")
            } else { fixture("앞뒤", false).encode(wire).unwrap() };
            let source_path = scratch.path().join(format!("source.{ext}"));
            let target_path = scratch.path().join(format!("target.{ext}"));
            std::fs::write(&source_path, &source_bytes).unwrap();
            std::fs::write(&target_path, &target_bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(source_path.clone())));
            place_caret(state, "가나다");
            dispatch(hwnd, MenuCommand::CaptureBodyPageText);
            assert!(state.body_page_text.get().is_some());
            let command = MenuCommand::PasteBodyPageWeight;
            if format == DocumentFormat::Hwpx {
                let bytes = rewrite_weight_part(&target_bytes, "Contents/header.xml",
                    r#"<hh:font id="0" face="함초롬돋움""#, r#"<hh:font id="0" face="Arial""#);
                let path = scratch.path().join("different-face.hwpx");
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(path.clone())));
                let before = place_caret(state, "뒤");
                dispatch(hwnd, command);
                assert!(state.preview.borrow().is_current_version(before));
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
            assert!(state.create_document_tab(hwnd, Some(target_path.clone())));
            let before = place_caret(state, "뒤");
            answer_for(hwnd, Reply::Cancel, command);
            assert!(state.preview.borrow().is_current_version(before));
            SOURCE_DURING_REVIEW.set(Some((source_path.clone(), target_bytes.clone())));
            answer_for(hwnd, Reply::ReplaceSource, command);
            assert!(state.preview.borrow().is_current_version(before));
            assert_eq!(std::fs::read(&source_path).unwrap(), target_bytes);
            std::fs::write(&source_path, &source_bytes).unwrap();

            let tab = state.active_document_tab();
            answer_for(hwnd, Reply::ChangeTab, command);
            assert_ne!(state.active_document_tab(), tab);
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), tab);
            assert!(state.preview.borrow().is_current_version(before));

            answer_for(hwnd, Reply::Approve, command);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, before.revision + 1);
            let output = scratch.path().join(format!("approved.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph(saved, destination).unwrap(), "앞가나다뒤");
            assert_eq!(editor.text_cut_bold_runs(saved, jueony_editor_native::DocumentSourceLocation::Body(destination),
                0.."앞가나다뒤".len()).unwrap(), vec!["앞가".len().."앞가나".len()]);
            dispatch(hwnd, MenuCommand::Undo);
            let view = state.preview.borrow();
            let undone = view.body_insertion().unwrap().0;
            let restored = view.recovery_snapshot(undone).unwrap().restore(&mut editor).unwrap();
            let baseline = editor.open_document(&target_bytes).unwrap();
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(baseline, format).unwrap());
            drop(view);
            dispatch(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(undone));
            assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
            assert_eq!(std::fs::read(target_path).unwrap(), target_bytes);
        }
    }

    fn rewrite_weight_part(bytes: &[u8], part: &str, old: &str, new: &str) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            if entry.name() != part {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            assert!(text.contains(old), "{part}");
            output.start_file(part, zip::write::SimpleFileOptions::default()
                .compression_method(entry.compression())).unwrap();
            output.write_all(text.replacen(old, new, 1).as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    fn exercise_rowless_hwpx() {
        use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand};
        use sha2::{Digest, Sha256};
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(first) =
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "PNG 원본 업무" }).unwrap()
        else { panic!("first workspace") };
        let WorkspaceChange::WorkspaceCreated(other) =
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap()
        else { panic!("other workspace") };
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();

        let fixture = |texts: [&str; 3]| {
            let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 0 };
            fixture.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph, bytes: 0..0 }, replacement: &texts.concat(),
            }).unwrap();
            for (index, text) in texts[..2].iter().enumerate() {
                fixture.insert_page_break(rhwp_wrap::TextPosition {
                    paragraph: BodyParagraph { paragraph: index, ..paragraph }, byte: text.len(),
                }).unwrap();
            }
            fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap()
        };
        let at = |index, text: &str| TextPosition { paragraph: Paragraph { section: 0, index }, byte: text.len() };
        let mut image = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut image, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
            writer.finish().unwrap();
        }
        let mut editor = open();
        let source = editor.open_document(&fixture(["앞쪽", "첫문단둘째문단", "뒤쪽"])).unwrap();
        let source = editor.split_paragraph(source, at(1, "첫문단")).unwrap().version;
        let source = editor.insert_inline_png(source, at(1, "첫문단"), PageLength(1800), PageLength(2400), &image).unwrap();
        let source_bytes = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
        let expected_sha = Sha256::digest(&source_bytes);
        let source_path = scratch.path().join("source.hwpx");
        std::fs::write(&source_path, &source_bytes).unwrap();

        let target_bytes = fixture(["대상앞", "대상중", "대상뒤"]);
        let baseline = editor.open_document(&target_bytes).unwrap();
        let canonical = editor.encode_document(baseline, DocumentFormat::Hwpx).unwrap();
        let target_path = scratch.path().join("target.hwpx");
        std::fs::write(&target_path, &target_bytes).unwrap();
        let incompatible = editor.open_document(&target_bytes).unwrap();
        let mut paper = editor.section_page_setup(incompatible, 0).unwrap();
        paper.paper_width.0 += 100;
        let incompatible = editor.set_section_page_setup(incompatible, 0, paper).unwrap();
        let wrong_path = scratch.path().join("other-paper.hwpx");
        std::fs::write(&wrong_path, editor.encode_document(incompatible, DocumentFormat::Hwpx).unwrap()).unwrap();

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        assert_eq!(MenuCommand::PasteBodyPageText as u32, 1622);
        assert_eq!(MenuCommand::CapturePngBodyPage as u32, 1627);
        assert_eq!(MenuCommand::AppendPngBodyPage as u32, 1628);
        let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
        for command in [MenuCommand::PasteBodyPageText, MenuCommand::CapturePngBodyPage, MenuCommand::AppendPngBodyPage] {
            assert!((0..unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(menu)) })
                .any(|index| unsafe { GetMenuItemID(menu, index) } == command as u32));
        }

        assert!(state.create_document_tab(hwnd, Some(source_path.clone())));
        let source_tab = state.active_document_tab().unwrap();
        state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap();
        let bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
        state.preview.borrow_mut().begin_text_drag(bounds.x + 1.0, bounds.y + 1.0);
        dispatch(hwnd, MenuCommand::CaptureBodyPageText);
        assert!(state.body_page_text.get().is_none());
        dispatch(hwnd, MenuCommand::CapturePngBodyPage);
        assert!(state.png_body_page.get().is_some());

        assert!(state.create_document_tab(hwnd, Some(wrong_path)));
        end_caret(state);
        let wrong = state.preview.borrow().body_insertion().unwrap().0;
        dispatch(hwnd, MenuCommand::AppendPngBodyPage);
        assert!(state.preview.borrow().is_current_version(wrong));

        assert!(state.create_document_tab(hwnd, Some(target_path.clone())));
        let target_tab = state.active_document_tab().unwrap();
        let before = end_caret(state);
        dispatch(hwnd, MenuCommand::PasteBodyPageText);
        assert!(state.preview.borrow().is_current_version(before));
        workspaces.refresh().unwrap();
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        dispatch(hwnd, MenuCommand::AppendPngBodyPage);
        assert!(state.preview.borrow().is_current_version(before));
        workspaces.refresh().unwrap();
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();

        let append = MenuCommand::AppendPngBodyPage;
        WORKSPACE_DURING_REVIEW.set(Some((workspace_path.clone(), other)));
        answer_for(hwnd, Reply::ChangeWorkspace, append);
        assert!(WORKSPACE_DURING_REVIEW.take().is_none());
        workspaces.refresh().unwrap();
        assert_eq!(workspaces.state().active_workspace(), Some(other));
        assert!(state.preview.borrow().is_current_version(before));
        assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
        answer_for(hwnd, Reply::Cancel, append);
        assert!(state.preview.borrow().is_current_version(before));
        SOURCE_DURING_REVIEW.set(Some((source_path.clone(), target_bytes.clone())));
        answer_for(hwnd, Reply::ReplaceSource, append);
        assert!(state.preview.borrow().is_current_version(before));
        assert_eq!(std::fs::read(&source_path).unwrap(), target_bytes);
        std::fs::write(&source_path, &source_bytes).unwrap();
        answer_for(hwnd, Reply::MoveCaret, append);
        assert_ne!(state.preview.borrow().body_insertion().unwrap().1.byte, "대상뒤".len());
        assert!(state.preview.borrow().is_current_version(before));
        assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
        end_caret(state);
        answer_for(hwnd, Reply::ChangeTab, append);
        assert_ne!(state.active_document_tab(), Some(target_tab));
        state.cycle_document_tab(hwnd, true);
        assert_eq!(state.active_document_tab(), Some(target_tab));
        assert!(state.preview.borrow().is_current_version(before));
        assert_eq!(state.preview.borrow().page_count().unwrap(), 3);

        end_caret(state);
        answer_for(hwnd, Reply::Approve, append);
        let edited = state.preview.borrow().body_insertion().unwrap().0;
        assert_eq!(edited.revision, before.revision + 1);
        assert_eq!(state.preview.borrow().page_count().unwrap(), 4);
        let path = scratch.path().join("appended.hwpx");
        state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        let original = editor.open_document(&source_bytes).unwrap();
        let expected = editor.page_layout(original, 1..2).unwrap().pages.remove(0);
        let output = editor.page_layout(reopened, 0..4).unwrap();
        assert_eq!(output.pages[..3], editor.page_layout(baseline, 0..3).unwrap().pages);
        let mut expected = expected;
        expected.index = 3;
        expected.pictures[0].owner = output.pages[3].pictures[0].owner;
        assert_eq!(output.pages[3], expected);
        let picture = &output.pages[3].pictures[0];
        assert_eq!(picture.png, image);
        let picture = picture.owner.unwrap();
        assert_eq!(editor.inline_png_size(reopened, picture), Ok((PageLength(1800), PageLength(2400))));
        assert_eq!(editor.paragraph(reopened, at(3, "").paragraph).unwrap(), "첫문단");
        assert_eq!(editor.paragraph(reopened, at(4, "").paragraph).unwrap(), "둘째문단");
        dispatch(hwnd, MenuCommand::Undo);
        let snapshot = state.preview.borrow().recovery_snapshot(state.preview.borrow().body_insertion().unwrap().0).unwrap();
        let restored = snapshot.restore(&mut editor).unwrap();
        assert_eq!(editor.encode_document(restored, DocumentFormat::Hwpx).unwrap(), canonical);
        assert_eq!(std::fs::read(target_path).unwrap(), target_bytes);
        for _ in 0..4 {
            if state.active_document_tab() == Some(source_tab) { break; }
            state.cycle_document_tab(hwnd, true);
        }
        assert_eq!(state.active_document_tab(), Some(source_tab));
        assert_eq!(Sha256::digest(std::fs::read(source_path).unwrap()), expected_sha);
        let text_path = scratch.path().join("ordinary-text.hwpx");
        std::fs::write(&text_path, &target_bytes).unwrap();
        assert!(state.create_document_tab(hwnd, Some(text_path)));
        let text_version = place_caret(state, "대상중");
        dispatch(hwnd, MenuCommand::CaptureBodyPageText);
        assert_eq!(state.body_page_text.get().map(|capture| capture.version), Some(text_version));
        end_caret(state);
        answer_for(hwnd, Reply::Approve, MenuCommand::PasteBodyPageText);
        assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, text_version.revision + 1);
        assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "대상뒤대상중");
        dispatch(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "대상뒤");
        println!("HWPX HWND 1622 text-only; 1627/1628 PNG: cancel, stale caret/tab, workspace/paper, reopen, one Undo and original SHA passed");
    }

    fn end_caret(state: &WindowState) -> DocumentVersion {
        let version = place_caret(state, "대상뒤");
        let mut preview = state.preview.borrow_mut();
        for _ in "대상뒤".chars() {
            preview.move_horizontal(Direction::Right, false);
        }
        assert_eq!(preview.body_insertion().unwrap().1.byte, "대상뒤".len());
        version
    }

    fn place_caret(state: &WindowState, text: &str) -> DocumentVersion {
        let mut preview = state.preview.borrow_mut();
        preview.find_body(text, FindDirection::Forward).unwrap();
        preview.move_horizontal(Direction::Left, false);
        state.sync_active_tsf(&mut preview);
        preview.body_insertion().unwrap().0
    }

    fn exercise() {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        assert!(state.create_document_tab(hwnd, None));
        let source_tab = state.active_document_tab();
        let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
        for command in [MenuCommand::CaptureBodyPageText, MenuCommand::PasteBodyPageText, MenuCommand::PasteBodyPageWeight] {
            assert!((0..unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(menu)) })
                .any(|index| unsafe { GetMenuItemID(menu, index) } == command as u32));
        }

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
            answer(hwnd, Reply::MovePage);
            assert!(state.preview.borrow().is_current_version(before));
            assert_eq!(state.preview.borrow().page().unwrap().index, 1);
            place_caret(state, "뒤쪽");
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

            let draft = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
            let mut png_bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut png_bytes, 2, 1);
                encoder.set_color(png::ColorType::Rgb);
                let mut writer = encoder.write_header().unwrap();
                writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
                writer.finish().unwrap();
            }
            let origin = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: "복사본문".len() };
            let size = (jueony_editor_native::PageLength(1800), jueony_editor_native::PageLength(1200));
            let draft = editor.insert_inline_png(draft, origin, size.0, size.1, &png_bytes).unwrap();
            let first_page = editor.page_layout(draft, 1..2).unwrap();
            let bounds = first_page.pages[0].pictures[0].bounds;
            let png_path = scratch.path().join(format!("inline.{suffix}"));
            let baseline = editor.encode_document(draft, format).unwrap();
            std::fs::write(&png_path, &baseline).unwrap();
            state.preview.borrow_mut().open_file(png_path.clone()).unwrap();
            dispatch(hwnd, MenuCommand::CaptureInlinePng);
            assert!(state.inline_png.get().is_none());
            let before = state.preview.borrow().body_insertion().unwrap().0;
            state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap();
            state.preview.borrow_mut().begin_text_drag(bounds.x + 1.0, bounds.y + 1.0);
            dispatch(hwnd, MenuCommand::CaptureInlinePng);
            assert!(state.inline_png.get().is_some());
            state.cycle_document_tab(hwnd, false);
            let other = state.preview.borrow().body_insertion().unwrap().0;
            dispatch(hwnd, MenuCommand::PasteInlinePng);
            assert!(state.preview.borrow().is_current_version(other));
            state.cycle_document_tab(hwnd, false);
            place_caret(state, "뒤쪽");
            answer_for(hwnd, Reply::Cancel, MenuCommand::PasteInlinePng);
            assert!(state.preview.borrow().is_current_version(before));
            let captured = state.inline_png.get().unwrap();
            let mut wrong_page = captured;
            wrong_page.page = 0;
            state.inline_png.set(Some(wrong_page));
            answer_for(hwnd, Reply::Approve, MenuCommand::PasteInlinePng);
            assert!(state.preview.borrow().is_current_version(before));
            state.inline_png.set(Some(captured));
            answer_for(hwnd, Reply::Approve, MenuCommand::PasteInlinePng);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, before.revision + 1);
            let output = scratch.path().join(format!("png-copy.{suffix}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = rhwp_wrap::open_document(&std::fs::read(output).unwrap()).unwrap();
            let destination = BodyParagraph { section: 0, paragraph: 2 };
            let addresses = reopened.pictures_in_paragraph(destination).unwrap();
            assert_eq!(addresses.len(), 1);
            let copied = reopened.body_png_picture(addresses[0]).unwrap();
            assert_eq!(copied.png, png_bytes);
            assert_eq!((copied.width.0, copied.height.0), (size.0.0, size.1.0));
            assert_eq!(reopened.body_picture_anchor(addresses[0]).unwrap().byte, 0);
            assert_eq!(reopened.pictures_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap().len(), 1);
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                let version = preview.body_insertion().unwrap().0;
                preview.recovery_snapshot(version).unwrap().restore(&mut editor).unwrap()
            };
            let canonical = editor.open_document(&baseline).unwrap();
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(canonical, format).unwrap());
            assert_eq!(std::fs::read(&png_path).unwrap(), baseline);
            let capture_page = || {
                let mut preview = state.preview.borrow_mut();
                preview.open_file(png_path.clone()).unwrap();
                preview.browse_page(PageDirection::Next).unwrap();
                let bounds = preview.page().unwrap().pictures[0].bounds;
                preview.begin_text_drag(bounds.x + 1.0, bounds.y + 1.0);
                drop(preview);
                dispatch(hwnd, MenuCommand::CapturePngBodyPage);
                assert!(state.png_body_page.get().is_some());
            };
            let end_caret = || {
                place_caret(state, "뒤쪽");
                state.preview.borrow_mut().move_horizontal(Direction::Right, false);
                state.preview.borrow_mut().move_horizontal(Direction::Right, false);
                state.preview.borrow().body_insertion().unwrap().0
            };
            capture_page();
            state.cycle_document_tab(hwnd, false);
            let other = state.preview.borrow().body_insertion().unwrap().0;
            dispatch(hwnd, MenuCommand::AppendPngBodyPage);
            assert!(state.preview.borrow().is_current_version(other));
            state.cycle_document_tab(hwnd, false);
            let baseline_version = end_caret();
            answer_for(hwnd, Reply::Cancel, MenuCommand::AppendPngBodyPage);
            assert!(state.preview.borrow().is_current_version(baseline_version));
            answer_for(hwnd, Reply::EditTarget, MenuCommand::AppendPngBodyPage);
            let edited = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(edited.revision, baseline_version.revision + 1);
            assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
            dispatch(hwnd, MenuCommand::AppendPngBodyPage);
            assert!(state.preview.borrow().is_current_version(edited));

            capture_page();
            let baseline_version = end_caret();
            answer_for(hwnd, Reply::Approve, MenuCommand::AppendPngBodyPage);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, baseline_version.revision + 1);
            assert_eq!(state.preview.borrow().page_count().unwrap(), 4);
            let output = scratch.path().join(format!("whole-png-page.{suffix}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let appended = rhwp_wrap::open_document(&std::fs::read(output).unwrap()).unwrap();
            let last = BodyParagraph { section: 0, paragraph: 3 };
            assert_eq!(appended.paragraph_text(last).unwrap(), "복사본문");
            let pictures = appended.pictures_in_paragraph(last).unwrap();
            assert_eq!(pictures.len(), 1);
            let last_png = pictures[0];
            assert_eq!(appended.body_picture_anchor(last_png).unwrap().byte, "복사본문".len());
            assert_eq!(appended.body_png_picture(last_png).unwrap().png, png_bytes);
            assert_eq!(appended.layout(rhwp_wrap::PageRange(0..4)).unwrap().total_pages, 4);
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                preview.recovery_snapshot(preview.body_insertion().unwrap().0).unwrap().restore(&mut editor).unwrap()
            };
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(canonical, format).unwrap());

            let table = editor.open_document(&baseline).unwrap();
            let table = editor.insert_table(table, TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 }, 1, 1).unwrap();
            let table_path = scratch.path().join(format!("mixed-table.{suffix}"));
            std::fs::write(&table_path, editor.encode_document(table, format).unwrap()).unwrap();
            state.preview.borrow_mut().open_file(table_path).unwrap();
            state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap();
            state.preview.borrow_mut().begin_text_drag(bounds.x + 1.0, bounds.y + 1.0);
            assert!(state.preview.borrow().picture_selection_bounds().is_some());
            dispatch(hwnd, MenuCommand::CapturePngBodyPage);
            assert!(state.png_body_page.get().is_none());
            let caption = match format {
                DocumentFormat::Hwp => include_bytes!("../tests/fixtures/picture-caption.hwp").as_slice(),
                DocumentFormat::Hwpx => include_bytes!("../tests/fixtures/picture-caption.hwpx").as_slice(),
            };
            let caption_path = scratch.path().join(format!("caption.{suffix}"));
            std::fs::write(&caption_path, caption).unwrap();
            state.preview.borrow_mut().open_file(caption_path).unwrap();
            let caption_bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
            state.preview.borrow_mut().begin_text_drag(caption_bounds.x + 1.0, caption_bounds.y + 1.0);
            assert!(state.preview.borrow().picture_selection_bounds().is_some());
            dispatch(hwnd, MenuCommand::CaptureInlinePng);
            assert!(state.inline_png.get().is_none());
            dispatch(hwnd, MenuCommand::CapturePngBodyPage);
            assert!(state.png_body_page.get().is_none());

            let multiple = editor.create_document().unwrap();
            let multiple = editor.paste_body(multiple, TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 },
                TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }, "앞쪽뒤쪽").unwrap().version;
            let front = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "앞쪽".len() };
            let multiple = editor.split_paragraph(multiple, front).unwrap().version;
            let back = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: "뒤쪽".len() };
            let multiple = editor.insert_inline_png(multiple, front, size.0, size.1, &png_bytes).unwrap();
            let multiple = editor.insert_inline_png(multiple, back, size.0, size.1, &png_bytes).unwrap();
            let multi_path = scratch.path().join(format!("multiple.{suffix}"));
            std::fs::write(&multi_path, editor.encode_document(multiple, format).unwrap()).unwrap();
            state.preview.borrow_mut().open_file(multi_path).unwrap();
            let multi_bounds = {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert_eq!(page.pictures.len(), 2);
                page.pictures[0].bounds
            };
            state.preview.borrow_mut().begin_text_drag(multi_bounds.x + 1.0, multi_bounds.y + 1.0);
            assert!(state.preview.borrow().picture_selection_bounds().is_some());
            dispatch(hwnd, MenuCommand::CaptureInlinePng);
            assert!(state.inline_png.get().is_none());

            let target_path = scratch.path().join(format!("cross-tab-target.{suffix}"));
            let target_bytes = fixture.encode(wire).unwrap();
            std::fs::write(&target_path, &target_bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(png_path.clone())));
            state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap();
            let bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
            state.preview.borrow_mut().begin_text_drag(bounds.x + 1.0, bounds.y + 1.0);
            dispatch(hwnd, MenuCommand::CapturePngBodyPage);
            assert!(state.png_body_page.get().is_some());
            assert!(state.create_document_tab(hwnd, Some(target_path.clone())));
            let before = place_caret(state, "뒤쪽");
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            let command = MenuCommand::AppendPngBodyPage;
            let target_tab = state.active_document_tab().unwrap();
            let scope = state.png_tab_scope.borrow()[&target_tab];
            state.png_tab_scope.borrow_mut().get_mut(&target_tab).unwrap().workspace =
                Some(serde_json::from_str("12345").unwrap());
            dispatch(hwnd, command);
            assert!(state.preview.borrow().is_current_version(before));
            state.png_tab_scope.borrow_mut().insert(target_tab, scope);
            answer_for(hwnd, Reply::Cancel, command);
            assert!(state.preview.borrow().is_current_version(before));
            answer_for(hwnd, Reply::EditTarget, command);
            assert_eq!(state.preview.borrow().page_count().unwrap(), 3);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, before.revision + 1);
            dispatch(hwnd, MenuCommand::Undo);
            place_caret(state, "뒤쪽");
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            answer_for(hwnd, Reply::Approve, command);
            assert_eq!(state.preview.borrow().page_count().unwrap(), 4);
            let output = scratch.path().join(format!("cross-tab-output.{suffix}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = rhwp_wrap::open_document(&std::fs::read(output).unwrap()).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 3 };
            let appended = reopened.pictures_in_paragraph(paragraph).unwrap()[0];
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "복사본문");
            assert_eq!(reopened.body_png_picture(appended).unwrap().png, png_bytes);
            dispatch(hwnd, MenuCommand::Undo);
            let restored = {
                let preview = state.preview.borrow();
                preview.recovery_snapshot(preview.body_insertion().unwrap().0).unwrap().restore(&mut editor).unwrap()
            };
            let original_target = editor.open_document(&target_bytes).unwrap();
            assert_eq!(editor.encode_document(restored, format).unwrap(), editor.encode_document(original_target, format).unwrap());
            assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes);
            let other_wire = if suffix == "hwp" { rhwp_wrap::DocumentFormat::Hwpx } else { rhwp_wrap::DocumentFormat::Hwp };
            let other_ext = if suffix == "hwp" { "hwpx" } else { "hwp" };
            let wrong = scratch.path().join(format!("cross-tab-wrong-{suffix}.{other_ext}"));
            std::fs::write(&wrong, fixture.encode(other_wire).unwrap()).unwrap();
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.preview.borrow().page().unwrap().index, 1);
            let bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
            state.preview.borrow_mut().begin_text_drag(bounds.x + 1.0, bounds.y + 1.0);
            dispatch(hwnd, MenuCommand::CapturePngBodyPage);
            assert!(state.png_body_page.get().is_some());
            assert!(state.create_document_tab(hwnd, Some(wrong)));
            let version = place_caret(state, "뒤쪽");
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            dispatch(hwnd, command);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(&png_path).unwrap(), baseline);
            state.close_active_tab(hwnd);
            state.preview.borrow_mut().open_file(target_path.clone()).unwrap();
            state.close_active_tab(hwnd);
            state.close_active_tab(hwnd);
            assert_eq!(state.active_document_tab(), source_tab);
        }
    }

    fn dispatch(owner: HWND, command: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    }

    fn answer(owner: HWND, reply: Reply) {
        answer_for(owner, reply, MenuCommand::PasteBodyPageText);
    }

    fn answer_for(owner: HWND, reply: Reply, command: MenuCommand) {
        thread_local! {
            static REPLY: Cell<Option<(Reply, MenuCommand)>> = const { Cell::new(None) };
            static UNEXPECTED_PAPER_TITLE: RefCell<Option<String>> = const { RefCell::new(None) };
        }
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some((reply, command)) = REPLY.get() else { return };
            let wrong_title = if command == MenuCommand::PasteBodyPagePaper {
                let mut title = [0u16; 128];
                let len = unsafe { GetWindowTextW(dialog, &mut title) };
                let title = String::from_utf16_lossy(&title[..len as usize]);
                if title == "원본 용지 유지 붙이기" {
                    false
                } else {
                    UNEXPECTED_PAPER_TITLE.with_borrow_mut(|value| *value = Some(title));
                    true
                }
            } else {
                false
            };
            let id = if wrong_title || matches!(reply, Reply::Cancel | Reply::TryTab) { IDNO } else { IDYES };
            let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id.0) }) else { return };
            let Some(state) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }) else { return };
            match (wrong_title, reply) {
                (true, _) => {}
                (false, Reply::EditTarget) => { state.preview.borrow_mut().committed_unit('x' as u16); }
                (false, Reply::TryTab) => state.cycle_document_tab(owner, false),
                (false, Reply::ChangeTab) => state.change_tab_during_test_prompt(owner),
                (false, Reply::ChangeWorkspace) => {
                    let (path, workspace) = WORKSPACE_DURING_REVIEW.take().unwrap();
                    WorkspaceStore::open(&path).unwrap()
                        .apply(jueony_editor_native::workspaces::WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                }
                (false, Reply::ReplaceSource) => {
                    let (path, bytes) = SOURCE_DURING_REVIEW.take().unwrap();
                    std::fs::write(path, bytes).unwrap();
                }
                (false, Reply::MoveCaret) => { state.preview.borrow_mut().move_horizontal(Direction::Left, false); }
                (false, Reply::MovePage) => { assert!(state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap()); }
                (false, Reply::Cancel | Reply::Approve) => {}
            }
            REPLY.set(None);
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(button, BM_CLICK, None, None);
            }
        }
        REPLY.set(Some((reply, command)));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x375, 30, Some(respond)) }, 0);
        dispatch(owner, command);
        let _ = unsafe { KillTimer(Some(owner), 0x375) };
        let pending = REPLY.take().is_some();
        let title = UNEXPECTED_PAPER_TITLE.with_borrow_mut(Option::take);
        assert!(title.is_none(), "command {} {reply:?}: unexpected modal title {title:?}", command as u32);
        let notice = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }
            .and_then(|state| state.preview.borrow().notice().map(str::to_owned));
        assert!(!pending, "command {} {reply:?}: modal response did not run; notice={notice:?}", command as u32);
    }
}
