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

use std::{fs, path::Path};

use jueony_editor_native::{
    model_runtime::ModelSelection,
    pdf_reference::PopplerPdfExtractor,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use reference_review_dialog::confirm_pdf_reference_transfer;
use reference_selection_dialog::{SelectedReference, select_workspace_citation};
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
