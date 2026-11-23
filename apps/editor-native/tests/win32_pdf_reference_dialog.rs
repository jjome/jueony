#![cfg(windows)]

#[path = "../src/reference_review_dialog.rs"]
mod reference_review_dialog;
#[path = "../src/reference_selection_dialog.rs"]
mod reference_selection_dialog;

use std::{cell::Cell, fs, path::Path};

use jueony_editor_native::{
    model_runtime::ModelSelection,
    pdf_reference::PopplerPdfExtractor,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use reference_review_dialog::confirm_pdf_reference_transfer;
use reference_selection_dialog::{SelectedReference, select_workspace_citation};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::WindowsAndMessaging::{
            CallNextHookEx, CreateWindowExW, DestroyWindow, GW_OWNER, GetDlgItem, GetWindow,
            GetWindowTextLengthW, GetWindowTextW, HCBT_ACTIVATE, IDCANCEL, IDOK, LBN_SELCHANGE,
            LB_GETCOUNT, LB_GETTEXT, LB_SETCURSEL, LB_SETSEL, MSG, PostMessageW, SendMessageW,
            SetDlgItemTextW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT, WH_GETMESSAGE,
            WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WS_POPUP,
        },
    },
    core::{PCWSTR, w},
};

const CHECK: u32 = WM_APP + 91;
const NEEDLE: &str = "둘째 쪽 한글";
thread_local! {
    static OWNER: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PASSED: Cell<u8> = const { Cell::new(0) };
    static APPROVE: Cell<bool> = const { Cell::new(false) };
}

windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

fn control(dialog: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(Some(dialog), id) }.unwrap_or_default()
}

fn text(window: HWND) -> String {
    let mut buffer = vec![0; unsafe { GetWindowTextLengthW(window) } as usize + 1];
    let count = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..count])
}

fn command(dialog: HWND, id: i32, notification: u32) {
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM((notification as usize) << 16 | id as usize)),
        Some(LPARAM(control(dialog, id).0 as isize))) };
}

fn exercise(dialog: HWND) -> bool {
    let title = text(dialog);
    if title == "연결된 참고 문서 선택" {
        let files = control(dialog, 103);
        if unsafe { SendMessageW(files, LB_GETCOUNT, None, None) }.0 != 1 {
            return false;
        }
        unsafe { SendMessageW(files, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(0))) };
        command(dialog, 103, LBN_SELCHANGE);
    } else if title == "참고 자료 인용문 선택" {
        let query: Vec<_> = NEEDLE.encode_utf16().chain([0]).collect();
        if unsafe { SetDlgItemTextW(dialog, 107, PCWSTR(query.as_ptr())) }.is_err() {
            return false;
        }
        command(dialog, 108, 0);
        let matches = control(dialog, 109);
        if unsafe { SendMessageW(matches, LB_GETCOUNT, None, None) }.0 != 1 {
            return false;
        }
        let mut row = [0u16; 256];
        let count = unsafe { SendMessageW(matches, LB_GETTEXT, Some(WPARAM(0)),
            Some(LPARAM(row.as_mut_ptr() as isize))) }.0;
        if count <= 0 || String::from_utf16_lossy(&row[..count as usize]) != "sample.pdf · 2쪽" {
            return false;
        }
        unsafe { SendMessageW(matches, LB_SETCURSEL, Some(WPARAM(0)), None) };
        command(dialog, 109, LBN_SELCHANGE);
        if text(control(dialog, 110)) != NEEDLE {
            return false;
        }
    } else if title == "참고 자료 인용문 전송 확인" {
        let excerpts = text(control(dialog, 102));
        if !excerpts.contains("sample.pdf") || !excerpts.contains("2쪽") || !excerpts.contains(NEEDLE)
            || excerpts.contains("Gamma Three") || excerpts.contains("Alpha One") {
            return false;
        }
        PASSED.set(PASSED.get() + 1);
        command(dialog, if APPROVE.get() { IDOK.0 } else { IDCANCEL.0 }, 0);
        return true;
    } else {
        return false;
    }
    PASSED.set(PASSED.get() + 1);
    command(dialog, IDOK.0, 0);
    true
}

unsafe extern "system" fn activate(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
    if code == HCBT_ACTIVATE as i32 {
        let dialog = HWND(word.0 as _);
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(OWNER.get()) {
            let _ = unsafe { PostMessageW(Some(dialog), CHECK, WPARAM(0), LPARAM(0)) };
        }
    }
    unsafe { CallNextHookEx(None, code, word, data) }
}

unsafe extern "system" fn message(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(message) = unsafe { (data.0 as *const MSG).as_ref() } {
            if message.message == CHECK && !exercise(message.hwnd) {
                let _ = unsafe { PostMessageW(Some(message.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
    }
    unsafe { CallNextHookEx(None, code, word, data) }
}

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
    OWNER.set(owner);
    let thread = unsafe { GetCurrentThreadId() };
    let activate_hook = unsafe { SetWindowsHookExW(WH_CBT, Some(activate), None, thread) }.unwrap();
    let message_hook = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(message), None, thread) }.unwrap();
    let source = select_workspace_citation(owner, &mut store, Some(&extractor), WorkspaceStore::read_linked_document)
        .unwrap().expect("no PDF was selected");
    let SelectedReference::Pdf { references, citation } = source else { panic!("expected PDF citation") };
    assert_eq!(citation.pdf().unwrap().page(), 2);
    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    for approved in [false, true] {
        APPROVE.set(approved);
        let review = references.capture_pdf_review(&mut store, &model, std::slice::from_ref(&citation)).unwrap();
        let received = confirm_pdf_reference_transfer(owner, review).unwrap();
        assert_eq!(received.is_some(), approved);
        if let Some(token) = received {
            references.consume_pdf_approval(&mut store, &model, token).unwrap();
        }
    }
    unsafe {
        UnhookWindowsHookEx(message_hook).unwrap();
        UnhookWindowsHookEx(activate_hook).unwrap();
        DestroyWindow(owner).unwrap();
    }
    assert_eq!(PASSED.get(), 4);
    assert_eq!(fs::read(linked.join("sample.pdf")).unwrap(), bytes);
}
