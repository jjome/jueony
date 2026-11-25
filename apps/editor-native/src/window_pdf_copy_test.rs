use super::*;

type Approval = fn(&Path, &Path, &str) -> bool;
thread_local! {
    pub(super) static PDF_APPROVAL: Cell<Option<Approval>> = const { Cell::new(None) };
}

#[test]
fn pdf_copy_menu_review_cancel_then_preserve_source_and_new_target() {
    use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, PDF_SOURCE_REQUEST};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetDlgItem, GetWindow, GW_ENABLEDPOPUP, KillTimer, SendMessageW, SetTimer, SW_SHOWNOACTIVATE,
    };
    if std::env::var_os("JUEONY_IMPORT_TEST_PDF").is_none() {
        eprintln!("PDF menu fixture omitted; set JUEONY_IMPORT_TEST_PDF and JUEONY_PDFTOTEXT to run.");
        return;
    }

    unsafe extern "system" fn answer(hwnd: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(hwnd, GW_ENABLEDPOPUP) }) else { return };
        if dialog == hwnd || unsafe { GetDlgItem(Some(dialog), IDYES.0) }.is_err() { return; }
        let button = if timer == 18021 { IDNO } else { IDYES };
        unsafe {
            let _ = KillTimer(Some(hwnd), timer);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
        }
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
        let choose = |cancel, approval: Option<Approval>, timer| {
            PDF_SOURCE_REQUEST.set(Some((source.clone(), cancel)));
            if !cancel { FORM_SAVE_REQUEST.set(Some((target.clone(), false))); }
            PDF_APPROVAL.set(approval);
            if let Some(timer) = timer {
                unsafe { assert_ne!(SetTimer(Some(hwnd), timer, 15, Some(answer)), 0); }
            }
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ImportPdfCopy as usize)), None); }
            assert!(PDF_SOURCE_REQUEST.take().is_none());
            assert!(FORM_SAVE_REQUEST.take().is_none());
            assert!(PDF_APPROVAL.take().is_none());
        };

        choose(true, None, None);
        assert!(!target.exists());
        choose(false, None, Some(18021));
        assert!(!target.exists());
        choose(false, Some(|source, _, message| {
            assert!(message.contains("추출할 수 있는 텍스트가 없는 쪽: 2"));
            assert!(message.contains("추출 계획 SHA-256"));
            assert!(message.contains("OCR은 수행하지 않습니다"));
            let mut changed = std::fs::read(source).unwrap();
            changed.extend_from_slice(b"\n% reviewed source changed\n");
            std::fs::write(source, changed).unwrap();
            true
        }), None);
        assert!(!target.exists());
        assert!(state.preview.borrow().notice().unwrap().contains("추출 계획이 변경"));
        std::fs::write(&source, &bytes).unwrap();
        choose(false, Some(|_, target, _| {
            std::fs::write(target, b"external target").unwrap();
            true
        }), None);
        assert_eq!(std::fs::read(&target).unwrap(), b"external target");
        assert_eq!(state.active_document_tab(), active);
        std::fs::remove_file(&target).unwrap();

        choose(false, None, Some(18022));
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
