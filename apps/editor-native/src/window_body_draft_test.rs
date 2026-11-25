use super::*;
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, workspaces::WorkspaceCommand};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_ENABLEDPOPUP, GW_OWNER, GetWindow, GetWindowTextW, IDCANCEL, IDOK,
    KillTimer, SW_SHOWNOACTIVATE, SetTimer,
};

const DRAFT: &str = "  새 문서 초안 한글 🧩  ";
const ORIGINAL: &str = "기존 문서 본문";

thread_local! {
    static WORKSPACES: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static DISPLAYED: Cell<bool> = const { Cell::new(false) };
    static CASE: Cell<&'static str> = const { Cell::new("") };
}

unsafe extern "system" fn answer_draft(owner: HWND, _: u32, _: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let mut title = [0u16; 64];
    let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..length]) != "새 본문 초안 승인" { return; }
    let mut child = None;
    while let Ok(label) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
        let mut text = [0u16; 2048];
        let length = unsafe { GetWindowTextW(label, &mut text) }.max(0) as usize;
        if String::from_utf16_lossy(&text[..length]).ends_with(DRAFT) { DISPLAYED.set(true); }
        child = Some(label);
    }
    let case = CASE.get();
    if case == "stale" {
        WORKSPACES.with_borrow(|path| {
            let mut store = WorkspaceStore::open(path.as_ref().unwrap()).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "전환한 업무" }).unwrap();
        });
    }
    let action = if case == "decline" { IDCANCEL } else { IDOK };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None); }
}

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn a001_approved_body_draft_opens_only_a_new_tab_in_both_formats() {
    on_test_desktop("A001BodyDraft", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "초안 검토 업무" }).unwrap();
        WORKSPACES.set(Some(directory));
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut source = jueony_editor_native::open();
        let blank = source.create_document().unwrap();
        let version = source.replace_text(ReplaceText { version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: ORIGINAL }).unwrap();
        let tab_count = || state.tabs.borrow().as_ref().unwrap().session.entries().len();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("original.{ext}"));
            let bytes = source.encode_document(version, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(input.clone())));
            let old_tab = state.active_document_tab();
            let before = state.preview.borrow().text_snapshot().unwrap().version;
            let count = tab_count();
            assert!(!state.review_new_body_draft(owner, "bad\nparagraph"));
            assert_eq!(tab_count(), count);
            for case in ["decline", "stale", "approve"] {
                // Keep the second format's stale switch distinct from the first.
                if case == "stale" {
                    WORKSPACES.with_borrow(|path| {
                        let mut store = WorkspaceStore::open(path.as_ref().unwrap()).unwrap();
                        let active = store.state().active_workspace().unwrap();
                        store.apply(WorkspaceCommand::RenameWorkspace { workspace: active, name: &format!("전환 전 {ext}") }).unwrap();
                    });
                }
                CASE.set(case);
                DISPLAYED.set(false);
                let timer = unsafe { SetTimer(Some(owner), 6091, 20, Some(answer_draft)) };
                assert_ne!(timer, 0);
                let accepted = state.review_new_body_draft(owner, DRAFT);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(DISPLAYED.get());
                assert_eq!(accepted, case == "approve");
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                if !accepted {
                    assert_eq!(tab_count(), count);
                    assert_eq!(state.active_document_tab(), old_tab);
                    let preview = state.preview.borrow();
                    assert!(preview.is_current_version(before));
                    assert_eq!(preview.text_snapshot().unwrap().text, ORIGINAL);
                    continue;
                }
                assert_eq!(tab_count(), count + 1);
                assert_ne!(state.active_document_tab(), old_tab);
                {
                    let tabs = state.tabs.borrow();
                    let old = tabs.as_ref().unwrap().session.parked_preview(old_tab.unwrap()).unwrap();
                    assert!(old.is_current_version(before));
                    assert_eq!(old.text_snapshot().unwrap().text, ORIGINAL);
                }
                let output = scratch.path().join(format!("draft.{ext}"));
                {
                    let mut preview = state.preview.borrow_mut();
                    assert_eq!(preview.text_snapshot().unwrap().text, DRAFT);
                    assert!(preview.file_path().is_none());
                    assert!(!output.exists());
                    preview.save_new_file(output.clone()).unwrap();
                }
                let mut reopened = jueony_editor_native::open();
                let output_version = reopened.open_file(output).unwrap();
                assert_eq!(reopened.paragraph(output_version, paragraph), Ok(DRAFT));
            }
            assert!(!state.model_session.has_request());
            assert!(!state.model_session.has_review());
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            println!("{ext}/draft: verified");
        }
    });
}
