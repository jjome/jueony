use super::*;
use crate::profile_directory::MACRO_TEST_PROFILE;
use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentFormat, DocumentSourceLocation, Paragraph, ReplaceCellText,
    TextPosition,
};
use std::{cell::Cell, time::Duration};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GetDlgItem, GetDlgItemTextW, GetWindow, IDCANCEL, IDOK, KillTimer, LB_GETCOUNT,
    LB_SETCURSEL, PostQuitMessage, SW_SHOWNOACTIVATE, SendDlgItemMessageW, SendMessageW,
    SetTimer, ShowWindow,
};

#[derive(Clone, Copy, Debug)]
enum Decision { Cancel, Jump, Stale }

thread_local! {
    pub(super) static PICKER_RESULT: Cell<Option<Option<PathBuf>>> = const { Cell::new(None) };
    static DRIVE: Cell<Option<(Decision, Instant)>> = const { Cell::new(None) };
    static REVIEW: Cell<Option<bool>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive_comparison(owner: HWND, _: u32, _: usize, _: u32) {
    let Some((decision, deadline)) = DRIVE.get() else { return };
    let popup = unsafe {
        GetWindow(owner, GW_ENABLEDPOPUP).ok()
            .filter(|popup| *popup != owner && GetDlgItem(Some(*popup), 108).is_ok())
    };
    let Some(popup) = popup else {
        if Instant::now() >= deadline {
            DRIVE.set(None);
            unsafe { PostQuitMessage(1) };
        }
        return;
    };
    DRIVE.set(None);
    let read = |id| {
        let mut units = [0; 256];
        let len = unsafe { GetDlgItemTextW(popup, id, &mut units) } as usize;
        String::from_utf16_lossy(&units[..len])
    };
    let count = unsafe { SendDlgItemMessageW(popup, 110, LB_GETCOUNT, WPARAM(0), LPARAM(0)) }.0;
    REVIEW.set(Some(count == 1 && read(108).contains("2행 1열") && read(109).contains("1,450만 원")));
    if matches!(decision, Decision::Stale)
        && let Some(state) = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }
    {
        state.change_tab_during_test_prompt(owner);
    }
    let button = if matches!(decision, Decision::Cancel) { IDCANCEL } else {
        unsafe { SendDlgItemMessageW(popup, 110, LB_SETCURSEL, WPARAM(0), LPARAM(0)) };
        IDOK
    };
    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(button.0 as usize)), None) };
}

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn compare_body_menu_selects_cell_in_both_formats() {
    // Closing each editor posts WM_QUIT. Use separate modal message queues.
    on_test_desktop("CompareHwp", |_| exercise_comparison(DocumentFormat::Hwp, "hwp"));
    on_test_desktop("CompareHwpx", |_| exercise_comparison(DocumentFormat::Hwpx, "hwpx"));
}

fn exercise_comparison(format: DocumentFormat, extension: &str) {
    let scratch = tempfile::tempdir().unwrap();
    MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
    let [before, after] = ["before", "after"].map(|stem| scratch.path().join(stem).with_extension(extension));
    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let original = editor.insert_table(blank, at, 2, 2).unwrap();
    let table = editor.tables(original, at.paragraph).unwrap()[0];
    let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
    let original_bytes = editor.encode_document(original, format).unwrap();
    let revised = editor.replace_cell_text(ReplaceCellText {
        version: original, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "1,450만 원",
    }).unwrap().version;
    let revised = editor.encode_document(revised, format).unwrap();
    std::fs::write(&before, &original_bytes).unwrap();
    std::fs::write(&after, &revised).unwrap();

    let window = Window::create().unwrap();
    window.state.enable_document_tabs(window.hwnd).unwrap();
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    let blank_tab = window.state.active_document_tab();
    assert!(window.state.create_document_tab(window.hwnd, Some(before.clone())));
    let source_tab = window.state.active_document_tab();
    let snapshot = || {
        let preview = window.state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (snapshot.version, snapshot.paragraph, snapshot.caret)
    };
    let base = snapshot();
    let command = |cancel_picker: bool, decision: Option<Decision>| {
        PICKER_RESULT.set(Some((!cancel_picker).then(|| after.clone())));
        DRIVE.set(decision.map(|decision| (decision, Instant::now() + Duration::from_secs(12))));
        REVIEW.set(None);
        let timer = unsafe { SetTimer(Some(window.hwnd), 0x431, 20, Some(drive_comparison)) };
        assert_ne!(timer, 0);
        window.state.run_file_command(window.hwnd, FileCommand::CompareBody);
        unsafe { KillTimer(Some(window.hwnd), timer) }.unwrap();
        assert!(PICKER_RESULT.take().is_none(), "file picker was not reached");
        let notice = window.state.preview.borrow().notice().map(str::to_owned);
        assert_eq!(REVIEW.take(), decision.map(|_| true), "{extension} comparison dialog for {decision:?}, notice: {notice:?}");
        assert!(!window.state.file_prompt.get());
    };
    command(true, None);
    assert_eq!(snapshot(), base);
    command(false, Some(Decision::Cancel));
    assert_eq!(snapshot(), base);
    command(false, Some(Decision::Jump));
    assert_eq!(snapshot(), (base.0, DocumentSourceLocation::Cell(cell), 0));
    assert_eq!(window.state.active_document_tab(), source_tab);
    command(false, Some(Decision::Stale));
    assert_eq!(window.state.active_document_tab(), blank_tab);
    assert!(matches!(snapshot().1, DocumentSourceLocation::Body(_)));
    assert_eq!(std::fs::read(before).unwrap(), original_bytes);
    assert_eq!(std::fs::read(after).unwrap(), revised);
}
