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
