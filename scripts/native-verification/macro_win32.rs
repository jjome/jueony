use super::*;
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK,
    PostMessageW, SetDlgItemTextW, SW_SHOWNOACTIVATE,
};

thread_local! {
    static PHASE: Cell<u8> = const { Cell::new(0) };
    static ACCEPT: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn drive_review(owner: HWND, _: u32, _: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let mut title = [0u16; 80];
    let length = unsafe { GetWindowTextW(dialog, &mut title) } as usize;
    let phase = PHASE.get();
    let action = match String::from_utf16_lossy(&title[..length]).as_str() {
        "본문 반복 치환" if phase == 0 => {
            let filled = unsafe {
                SetDlgItemTextW(dialog, 590, windows::core::w!("old")).is_ok()
                    && SetDlgItemTextW(dialog, 591, windows::core::w!("새📝")).is_ok()
            };
            PHASE.set(if filled { 1 } else { 255 });
            if filled { IDOK } else { IDCANCEL }
        }
        "본문 반복 치환 확인" if phase == 1 => {
            let contains = |id, expected: &str| {
                let Ok(control) = (unsafe { GetDlgItem(Some(dialog), id) }) else { return false };
                let mut text = [0u16; 160];
                let length = unsafe { GetWindowTextW(control, &mut text) } as usize;
                String::from_utf16_lossy(&text[..length]).contains(expected)
            };
            let displayed = contains(108, "old") && contains(109, "새📝");
            PHASE.set(if displayed { 2 } else { 255 });
            if displayed && ACCEPT.get() { IDOK } else { IDCANCEL }
        }
        _ => return,
    };
    let _ = unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(action.0 as usize), LPARAM(0)) };
}

#[test]
fn native_body_macro_cancel_approve_reopen_and_undo() {
    on_test_desktop("IndependentMacro", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let document = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: "old + old",
        }).unwrap();
        let command = |id| window_body_font::tests::send_command(hwnd, id);
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let source = scratch.path().join(format!("input.{extension}"));
            let bytes = editor.encode_document(document, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(hwnd, source.clone());
            let snapshot = || {
                let preview = window.state.preview.borrow();
                let view = preview.text_snapshot().unwrap();
                (view.version, view.text.to_owned())
            };
            let base = snapshot().0;
            for accept in [false, true] {
                PHASE.set(0);
                ACCEPT.set(accept);
                let timer = unsafe { SetTimer(Some(hwnd), 0x843, 25, Some(drive_review)) };
                assert_ne!(timer, 0);
                command(MenuCommand::MacroReplace);
                let _ = unsafe { KillTimer(Some(hwnd), timer) };
                assert_eq!(PHASE.get(), 2, "{extension} {accept}");
                let (version, current) = snapshot();
                assert_eq!(version.revision, base.revision + u64::from(accept));
                assert_eq!(current, if accept { "새📝 + 새📝" } else { "old + old" });
            }
            let output = scratch.path().join(format!("applied.{extension}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("새📝 + 새📝"));
            command(MenuCommand::Undo);
            assert_eq!(snapshot().1, "old + old");
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            println!("{extension}: Win32 cancel, approval, reopen, Undo and original bytes");
        }
    });
}
