use super::*;

type Approval = fn(&Path, &Path, &str) -> bool;
thread_local! {
    pub(super) static PDF_APPROVAL: Cell<Option<Approval>> = const { Cell::new(None) };
}

#[test]
fn pdf_copy_menu_review_cancel_then_preserve_source_and_new_target() {
    use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, PDF_SOURCE_REQUEST};
    use super::window_tabs_test::answer_text_import_review;
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, SW_SHOWNOACTIVATE};
    if std::env::var_os("JUEONY_IMPORT_TEST_PDF").is_none() {
        eprintln!("PDF menu fixture omitted; set JUEONY_IMPORT_TEST_PDF and JUEONY_PDFTOTEXT to run.");
        return;
    }

    window_tabs_test::on_worker_desktop("pdf_copy_menu_review_cancel_then_preserve_source_and_new_target", || {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.pdf");
        let target = folder.path().join("copy.hwpx");
        let bytes = std::fs::read(std::env::var_os("JUEONY_IMPORT_TEST_PDF").unwrap()).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.load_view_profile(ProfileDirectory::from_local_app_data(folder.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(hwnd).unwrap();
        let active = state.active_document_tab();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let choose = |cancel, approval: Option<Approval>| {
            PDF_SOURCE_REQUEST.set(Some((source.clone(), cancel)));
            if !cancel { FORM_SAVE_REQUEST.set(Some((target.clone(), false))); }
            PDF_APPROVAL.set(approval);
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ImportPdfCopy as usize)), None); }
            assert!(PDF_SOURCE_REQUEST.take().is_none());
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert!(PDF_APPROVAL.take().is_none());
        };

        choose(true, None);
        assert!(!target.exists());
        let reject = answer_text_import_review(hwnd, "PDF 텍스트 사본 검토", false);
        choose(false, None);
        let review = reject.join().unwrap();
        for expected in ["원본 쪽 수: 3", "추출할 수 있는 텍스트가 없는 쪽: 2", "추출 계획 SHA-256",
            "원본의 읽기 순서와 다를 수 있습니다", "배치, 서식, 표, 단, 이미지, 링크, 양식 및 주석은 보존되지 않습니다",
            "OCR은 수행하지 않습니다"] {
            assert!(review.contains(expected), "missing in owned PDF review: {expected}");
        }
        assert!(!target.exists());
        assert_eq!(state.active_document_tab(), active);
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        choose(false, Some(|source, _, message| {
            assert!(message.contains("추출할 수 있는 텍스트가 없는 쪽: 2"));
            assert!(message.contains("추출 계획 SHA-256"));
            assert!(message.contains("OCR은 수행하지 않습니다"));
            let mut changed = std::fs::read(source).unwrap();
            changed.extend_from_slice(b"\n% reviewed source changed\n");
            std::fs::write(source, changed).unwrap();
            true
        }));
        assert!(!target.exists());
        assert!(state.preview.borrow().notice().unwrap().contains("추출 계획이 변경"));
        std::fs::write(&source, &bytes).unwrap();
        choose(false, Some(|_, target, _| {
            std::fs::write(target, b"external target").unwrap();
            true
        }));
        assert_eq!(std::fs::read(&target).unwrap(), b"external target");
        assert_eq!(state.active_document_tab(), active);
        std::fs::remove_file(&target).unwrap();

        let accept = answer_text_import_review(hwnd, "PDF 텍스트 사본 검토", true);
        choose(false, None);
        assert_eq!(accept.join().unwrap(), review);
        assert_ne!(state.active_document_tab(), active);
        assert_eq!(state.preview.borrow().file_path(), Some(target.as_path()));
        let mut reader = jueony_editor_native::open();
        let reopened = reader.open_file(target).unwrap();
        let layout = reader.page_layout(reopened, 0..3).unwrap();
        assert_eq!(layout.total_pages, 3);
        let text = |page: usize| layout.pages[page].text.iter().map(|run| run.text.as_str()).collect::<String>();
        assert!(text(0).contains("First page"));
        assert!(text(1).trim().is_empty());
        assert!(text(2).contains("Last page"));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    });
}

#[test]
fn pdf_ocr_copy_menu_shows_recognition_and_reopens_only_after_approval() {
    use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, PDF_SOURCE_REQUEST};
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{GW_ENABLEDPOPUP, GetDlgItem, GetWindow, GetWindowTextW, KillTimer,
            SendMessageW, SetDlgItemTextW, SetTimer, SW_SHOWNOACTIVATE},
    };
    use windows::core::w;

    const PAGE_TWO_APPROVAL: usize = 18034;

    thread_local! {
        static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
        static OCCUPY: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
        static CANCELLED_WHILE_RUNNING: Cell<bool> = const { Cell::new(false) };
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if popup == owner { return; }
        let mut units = [0; 64];
        let title_len = unsafe { GetWindowTextW(popup, &mut units) };
        let title = String::from_utf16_lossy(&units[..title_len.max(0) as usize]);
        if title == "PDF OCR 쪽과 언어" {
            let selection = match timer {
                18033 => w!("1 zz-ZZ"),
                PAGE_TWO_APPROVAL => w!("2 ko"),
                _ => w!("1 ko"),
            };
            if unsafe { SetDlgItemTextW(popup, 610, selection) }.is_ok() {
                unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(windows::Win32::UI::WindowsAndMessaging::IDOK.0 as usize)), None); }
            }
        } else if title == "스캔 PDF OCR 검토" {
            let Ok(approve) = (unsafe { GetDlgItem(Some(popup), 1) }) else { return };
            if timer == 18030 {
                CANCELLED_WHILE_RUNNING.set(!unsafe { IsWindowEnabled(approve) }.as_bool());
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    SendMessageW(popup, WM_COMMAND, Some(WPARAM(2)), None);
                }
                return;
            }
            if timer == 18033 { return; }
            if !unsafe { IsWindowEnabled(approve) }.as_bool() { return; }
            if let Ok(edit) = unsafe { GetDlgItem(Some(popup), 620) } {
                let mut text = [0; 4096];
                let length = unsafe { GetWindowTextW(edit, &mut text) };
                SHOWN.with(|value| value.replace(String::from_utf16_lossy(&text[..length.max(0) as usize])));
            }
            if let Some(path) = OCCUPY.with(|path| path.borrow_mut().take()) {
                let _ = std::fs::write(path, b"other writer");
            }
            let command = if timer == 18031 { 2 } else { 1 };
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), Some(LPARAM(approve.0 as isize)));
            }
        }
    }

    if std::env::var_os("JUEONY_OCR_TEST_PDF").is_none() {
        eprintln!("OCR menu fixture omitted; set JUEONY_OCR_TEST_PDF.");
        return;
    }
    window_tabs_test::on_worker_desktop("pdf_ocr_copy_menu_shows_recognition_and_reopens_only_after_approval", || {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("scan.pdf");
        let target = scratch.path().join("copy.hwpx");
        let bytes = std::fs::read(std::env::var_os("JUEONY_OCR_TEST_PDF").unwrap()).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let active = state.active_document_tab();
        let worker_absent = std::env::var_os("JUEONY_OCR_TEST_WORKER_ABSENT").is_some();
        let import = |source: &std::path::Path, target: &std::path::Path, cancel, timer| {
            PDF_SOURCE_REQUEST.set(Some((source.to_owned(), cancel)));
            if !cancel {
                FORM_SAVE_REQUEST.set(Some((target.to_owned(), false)));
                unsafe { assert_ne!(SetTimer(Some(hwnd), timer, 15, Some(drive)), 0); }
            }
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ImportPdfOcrCopy as usize)), None); }
            if !cancel {
                unsafe { let _ = KillTimer(Some(hwnd), timer); }
            }
            if !worker_absent && matches!(timer, 18031 | 18032 | PAGE_TWO_APPROVAL) {
                let shown = SHOWN.with(|value| value.take());
                let page = if timer == PAGE_TWO_APPROVAL { 2 } else { 1 };
                assert!(shown.contains("대한민국 한글 문서"), "{shown}");
                assert!(shown.contains(&format!("쪽: {page}    언어: ko")) && shown.contains("검토 계획 SHA-256"), "{shown}");
                assert!(shown.contains("이미지, 서식, 표, 링크, 주석"), "{shown}");
            }
            assert!(PDF_SOURCE_REQUEST.take().is_none() && FORM_SAVE_REQUEST.take().is_none());
        };
        let command = |cancel, timer| import(&source, &target, cancel, timer);
        command(true, 0);
        assert!(!target.exists());
        if worker_absent {
            command(false, 18032);
            assert!(state.preview.borrow().notice().unwrap().contains("jueony-doc.exe"));
            assert!(!target.exists());
            assert_eq!(state.active_document_tab(), active);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            return;
        }
        command(false, 18033);
        assert!(state.preview.borrow().notice().unwrap().contains("not installed"));
        assert!(!target.exists());
        command(false, 18030);
        assert!(CANCELLED_WHILE_RUNNING.get());
        assert!(!target.exists());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while crate::pdf_ocr_copy_dialog::worker_active() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(!target.exists());
        command(false, 18031);
        assert!(!target.exists());

        OCCUPY.with(|path| path.replace(Some(target.clone())));
        command(false, 18032);
        assert_eq!(std::fs::read(&target).unwrap(), b"other writer");
        assert_eq!(state.active_document_tab(), active);
        std::fs::remove_file(&target).unwrap();

        command(false, 18032);
        assert_ne!(state.active_document_tab(), active);
        assert_eq!(state.preview.borrow().file_path(), Some(target.as_path()));
        let mut reader = jueony_editor_native::open();
        let reopened = reader.open_file(target.clone()).unwrap();
        let layout = reader.page_layout(reopened, 0..1).unwrap();
        assert_eq!(layout.total_pages, 1);
        assert!(layout.pages[0].text.iter().any(|run| run.text.contains("대한민국 한글 문서")));
        assert_eq!(std::fs::read(&source).unwrap(), bytes);

        if let Some(fixture) = std::env::var_os("JUEONY_OCR_TEST_PAGE_TWO_PDF") {
            assert!(std::env::var_os("JUEONY_PDFTOTEXT").is_some(), "the page-2 case also verifies the text-only menu handoff");
            let scan = scratch.path().join("scan-page-two.pdf");
            let copy = scratch.path().join("copy-page-two.hwpx");
            let fixture = std::fs::read(fixture).unwrap();
            std::fs::write(&scan, &fixture).unwrap();
            let first_copy_tab = state.active_document_tab();
            let first_copy_bytes = std::fs::read(&target).unwrap();

            PDF_SOURCE_REQUEST.set(Some((scan.clone(), false)));
            FORM_SAVE_REQUEST.set(Some((copy.clone(), true)));
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ImportPdfCopy as usize)), None); }
            assert!(PDF_SOURCE_REQUEST.take().is_none());
            assert_eq!(FORM_SAVE_REQUEST.take(), Some((copy.clone(), true)));
            assert_eq!(state.preview.borrow().notice(), Some("추출할 텍스트가 없습니다. 파일 메뉴에서 ‘스캔 PDF 한 쪽을 OCR로 가져오기…’를 선택하세요."));
            assert!(!copy.exists());
            assert_eq!(state.active_document_tab(), first_copy_tab);

            import(&scan, &copy, false, PAGE_TWO_APPROVAL);
            assert_ne!(state.active_document_tab(), first_copy_tab);
            assert_eq!(state.preview.borrow().file_path(), Some(copy.as_path()));
            let reopened = reader.open_file(copy).unwrap();
            let layout = reader.page_layout(reopened, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert!(layout.pages[0].text.iter().any(|run| run.text.contains("대한민국 한글 문서")));
            assert_eq!(std::fs::read(scan).unwrap(), fixture);
            assert_eq!(std::fs::read(target).unwrap(), first_copy_bytes);
        }
    });
}
