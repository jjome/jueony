#![cfg(windows)]

#[path = "../src/clipboard.rs"]
mod clipboard;
#[path = "../src/pdf_ocr_copy_dialog.rs"]
mod pdf_ocr_copy_dialog;
#[path = "../src/reference_approval.rs"]
mod reference_approval;
#[path = "../src/reference_review_dialog.rs"]
mod reference_review_dialog;
#[path = "../src/reference_selection_dialog.rs"]
mod reference_selection_dialog;
#[path = "../src/story_dialog.rs"]
mod story_dialog;
// `clipboard.rs` and `story_dialog.rs` refer to these crate-root modules of the editor binary.
#[path = "../src/chart_image.rs"]
#[allow(dead_code)]
mod chart_image;
#[path = "../src/ole_insert.rs"]
#[allow(dead_code)]
mod ole_insert;
#[path = "../src/picture_input.rs"]
mod picture_input;
#[path = "../src/print_raster.rs"]
#[allow(dead_code)]
mod print_raster;

// `clipboard.rs` reads one 코드 형식 choice from the editor's preferences; these tests keep HTML.
mod phrases {
    pub(crate) fn html_paste_as_text() -> bool {
        false
    }
}

// `story_dialog.rs` opens the edit box's 글자 바꾸기 context menu through `edit_box_conversion.rs`,
// which needs the editor's preview and conversion dialog. These tests never open that menu.
mod edit_box_conversion {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

    pub(crate) fn context_menu(_edit: HWND, _owner: HWND, _position: LPARAM, _busy: &std::cell::Cell<bool>) {}

    pub(crate) fn shortcut(_edit: HWND, _owner: HWND, _key: WPARAM, _busy: &std::cell::Cell<bool>) -> bool {
        false
    }

    pub(crate) fn clear_block() {}

    pub(crate) fn remember_block(_edit: HWND) {}
}

// `story_dialog.rs` only needs the COM apartment guard from `file_dialog.rs`. That file has nested
// modules that do not resolve under `#[path]`, so this mirrors its `DialogApartment` exactly.
mod file_dialog {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};

    pub(crate) struct DialogApartment;

    impl DialogApartment {
        pub(crate) fn enter() -> windows::core::Result<Self> {
            // Both successful initialization and an existing STA require a matching CoUninitialize.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()? };
            Ok(Self)
        }
    }

    impl Drop for DialogApartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
}

// `reference_selection_dialog.rs` reopens the workspace store through the editor's workspace
// session. That module needs the editor's profile layer, so this mirrors `store_at` exactly.
mod workspace_session {
    #[allow(dead_code)]
    pub(crate) struct WorkspaceSession;

    impl WorkspaceSession {
        pub(crate) fn store_at(
            directory: &std::path::Path,
        ) -> Result<jueony_editor_native::workspaces::WorkspaceStore, jueony_editor_native::workspaces::WorkspaceStoreError> {
            jueony_editor_native::workspaces::WorkspaceStore::open(directory)
        }
    }
}

// `story_dialog.rs` runs its owned-focus tests on an isolated desktop through `crate::window`.
// This is the same desktop setup as `window_tabs_test::on_test_desktop`, without the window shell.
#[cfg(feature = "native-isolated-desktop-tests")]
mod window {
    use std::ffi::c_void;
    use std::ptr::null;
    use windows::Win32::Foundation::HANDLE;
    use windows::core::PCWSTR;

    pub(crate) fn on_test_desktop(label: &'static str, exercise: fn(usize)) {
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
        let (address, result) = std::thread::spawn(move || {
            let name: Vec<_> = format!("Jueony-{label}-{}", std::process::id()).encode_utf16().chain([0]).collect();
            // Read and write desktop objects and allow test windows and menus.
            let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null()) };
            assert!(!desktop.is_invalid(), "{}", windows::core::Error::from_thread());
            (desktop.0.addr(), std::panic::catch_unwind(|| exercise(desktop.0.addr())))
        }).join().unwrap();
        let close = unsafe { CloseDesktop(HANDLE(address as *mut c_void)) }.ok();
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        close.expect("CloseDesktop must release the isolated test handle");
    }
}

use std::{fs, path::Path};

use jueony_editor_native::{
    DocumentFormat, Paragraph, TextPosition, open,
    model_runtime::ModelSelection,
    pdf_reference::PopplerPdfExtractor,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use reference_review_dialog::confirm_pdf_reference_transfer;
use reference_selection_dialog::{SelectedReference, select_workspace_citation};
#[path = "support/office_ranking_corpus.rs"]
mod corpus;
#[path = "../src/reference_pdf_win32_driver.rs"]
mod driver;
use windows::{Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP}, core::w};

#[test]
#[ignore = "requires an interactive Windows session, JUEONY_PDFTOTEXT and JUEONY_PDF_UI_FIXTURE"]
fn win32_pdf_search_preview_and_explicit_approval() {
    let tool = std::env::var_os("JUEONY_PDFTOTEXT").unwrap();
    let extractor = PopplerPdfExtractor::new(Path::new(&tool)).unwrap();
    let bytes = fs::read(std::env::var_os("JUEONY_PDF_UI_FIXTURE").unwrap()).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    fs::create_dir(&linked).unwrap();
    fs::write(linked.join("sample.pdf"), &bytes).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "PDF 검증" }).unwrap()
    else { panic!("workspace not created") };
    store.attach_folder(workspace, &linked).unwrap();

    let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("PDF test"),
        WS_POPUP, 0, 0, 100, 100, None, None, None, None) }.unwrap();
    for approved in [false, true] {
        let (_, visited) = driver::drive(owner, false, move || approved, || {
            let source = select_workspace_citation(owner, &mut store, Some(&extractor), WorkspaceStore::read_linked_original_snapshot, |_| Ok(None))
                .unwrap().expect("no PDF was selected");
            let SelectedReference::Pdf { references, citation } = source else { panic!("expected PDF citation") };
            assert_eq!(citation.pdf().unwrap().page(), 2);
            let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
            let review = references.capture_pdf_review(&mut store, &model, &[citation]).unwrap();
            let received = confirm_pdf_reference_transfer(owner, review).unwrap();
            assert_eq!(received.is_some(), approved);
            if let Some(token) = received {
                references.consume_pdf_approval(&mut store, &model, token).unwrap();
            }
        });
        assert_eq!(visited, 3);
    }
    unsafe { DestroyWindow(owner).unwrap() };
    assert_eq!(fs::read(linked.join("sample.pdf")).unwrap(), bytes);
}

#[test]
#[ignore = "requires an interactive Windows session and trusted local pdftotext"]
fn win32_mixed_reference_no_hit_stops_before_approval() {
    use reference_selection_dialog::ReferenceSelectionDialogError;

    let tool = std::env::var_os("JUEONY_PDFTOTEXT").unwrap();
    let extractor = PopplerPdfExtractor::new(Path::new(&tool)).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    fs::create_dir(&profile).unwrap();
    let native = scratch.path().join("native-plus-excel");
    let office = scratch.path().join("pdf-plus-excel");
    fs::create_dir(&native).unwrap();
    fs::create_dir(&office).unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let version = editor.paste_body(blank, start, start, "합성 전시관 환기 공사 완료 예정일은 추후 공지한다.")
        .unwrap().version;
    for (name, format) in [("archive.hwpx", DocumentFormat::Hwpx), ("retired.hwp", DocumentFormat::Hwp)] {
        fs::write(native.join(name), editor.encode_document(version, format).unwrap()).unwrap();
    }
    let workbook = corpus::workbook();
    fs::write(native.join("cells.xlsx"), &workbook).unwrap();
    fs::write(office.join("cells.xlsx"), &workbook).unwrap();
    let pdf = corpus::pdf();
    fs::write(office.join("sample.pdf"), &pdf).unwrap();
    let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Mixed no-answer test"),
        WS_POPUP, 0, 0, 100, 100, None, None, None, None) }.unwrap();

    for (folder, count, background) in [(&native, 3, true), (&office, 2, false)] {
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 자료 부족" }).unwrap()
        else { panic!("workspace not created") };
        store.attach_folder(workspace, folder).unwrap();
        let mut invoke = || driver::drive_reference(owner, driver::Scenario {
            files: count, hits: 0, selection: 0, expected_rows: &[],
            verify_stale_query: false, insufficient_status: Some("자료 부족"),
            needle: "수장고 소방 공사 완료 예정일", label: "", location: "", excluded: &[],
        }, || panic!("no-answer must not open an approval dialog"), || {
            select_workspace_citation(owner, &mut store, Some(&extractor),
                WorkspaceStore::read_linked_original_snapshot, |_| Ok(None))
        });
        let (result, visited) = if background { driver::with_background_search(invoke) } else { invoke() };
        assert_eq!(visited, 2);
        assert!(matches!(result, Err(ReferenceSelectionDialogError::InsufficientEvidence)));
        if !background {
            let (result, visited) = driver::drive_close_search(owner, driver::Scenario {
                files: 2, hits: 5, selection: 0,
                expected_rows: &["cells.xlsx · 현행!C1", "cells.xlsx · 현행!C2",
                    "cells.xlsx · 현행!C10", "sample.pdf · 1쪽", "sample.pdf · 3쪽"],
                verify_stale_query: false, insufficient_status: None,
                needle: corpus::QUERY, label: "cells.xlsx", location: "현행!C1", excluded: &[],
            }, || select_workspace_citation(owner, &mut store, Some(&extractor),
                WorkspaceStore::read_linked_original_snapshot, |_| Ok(None)));
            assert_eq!(visited, 2);
            assert!(result.unwrap().is_none());
        }
    }
    unsafe { DestroyWindow(owner).unwrap() };
    assert_eq!(fs::read(native.join("cells.xlsx")).unwrap(), workbook);
    assert_eq!(fs::read(office.join("cells.xlsx")).unwrap(), workbook);
    assert_eq!(fs::read(office.join("sample.pdf")).unwrap(), pdf);
}
