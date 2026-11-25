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
