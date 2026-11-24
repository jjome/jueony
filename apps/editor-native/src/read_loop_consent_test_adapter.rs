use std::{cell::{Cell, RefCell}, ops::Range, sync::atomic::AtomicBool};

use jueony_editor_native::{
    DocumentSourceLocation, DocumentVersion, Paragraph,
    document_context::MAX_READ_CHARACTERS,
    document_read_loop::{MAX_TOOL_CALLS, Progress},
};
use serde_json::{Value, json};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            FindWindowW, GW_CHILD, GW_HWNDNEXT, GW_OWNER, GetDlgItem, GetWindow, GetWindowTextW,
            IDCANCEL, IDOK, KillTimer, MB_DEFBUTTON2, MB_OKCANCEL,
            MessageBoxW, PostMessageW, SendMessageW, SetTimer, WM_COMMAND,
        },
    },
    core::{PCWSTR, w},
};

use crate::preview::Preview;
use super::ApprovedLocalWire;

#[derive(PartialEq, Eq)]
struct Selection {
    version: DocumentVersion,
    paragraph: Paragraph,
    characters: Range<usize>,
    text: String,
}

fn selected(preview: &Preview) -> Option<Selection> {
    let snapshot = preview.text_snapshot().ok()?;
    let DocumentSourceLocation::Body(paragraph) = snapshot.paragraph else { return None };
    let anchor = snapshot.anchor?;
    let start = anchor.min(snapshot.caret);
    let end = anchor.max(snapshot.caret);
    if start == end {
        return None;
    }
    let start_scalar = snapshot.text.get(..start)?.chars().count();
    let text = snapshot.text.get(start..end)?;
    let count = text.chars().count();
    if count > MAX_READ_CHARACTERS || text.contains('\0') {
        return None;
    }
    Some(Selection {
        version: snapshot.version, paragraph, characters: start_scalar..start_scalar + count,
        text: text.to_owned(),
    })
}

fn confirm(owner: HWND, preview: &RefCell<Preview>) -> Option<ApprovedLocalWire> {
    let selection = selected(&preview.borrow())?;
    let message = format!(
        "구역 {} · 문단 {}\nUnicode 범위 {}..{}\n최대 {}회 조회 · 읽기 전용\n\n선택한 원문\n{}",
        selection.paragraph.section + 1, selection.paragraph.index + 1,
        selection.characters.start, selection.characters.end, MAX_TOOL_CALLS, selection.text,
    );
    if unsafe { MessageBoxW(Some(owner), wide(&message).as_pcwstr(), w!("문서 읽기 승인"), MB_OKCANCEL | MB_DEFBUTTON2) } != IDOK {
        return None;
    }
    let preview = preview.borrow();
    if selected(&preview)? != selection {
        return None;
    }
    ApprovedLocalWire::approve(&preview, selection.paragraph, selection.characters.clone(), |version, paragraph, range| {
        (version, paragraph, range) == (selection.version, selection.paragraph, &selection.characters)
    })
}

struct Wide(Vec<u16>);

impl Wide {
    fn as_pcwstr(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}

fn wide(text: &str) -> Wide {
    Wide(text.encode_utf16().chain([0]).collect())
}

struct DialogCheck {
    title: &'static str,
    fragments: &'static [&'static str],
    button: i32,
}

thread_local! {
    static CHECK: Cell<Option<DialogCheck>> = const { Cell::new(None) };
    static FOLLOW: Cell<Option<DialogCheck>> = const { Cell::new(None) };
    static MATCHED: Cell<bool> = const { Cell::new(false) };
    static DEFAULT_CANCEL: Cell<bool> = const { Cell::new(false) };
}

fn drive<T>(owner: HWND, expectation: DialogCheck, show: impl FnOnce() -> T) -> T {
    CHECK.set(Some(expectation));
    MATCHED.set(true);
    DEFAULT_CANCEL.set(false);
    let timer = unsafe { SetTimer(Some(owner), 194, 25, Some(click_owned_dialog)) };
    assert_ne!(timer, 0);
    let result = show();
    let _ = unsafe { KillTimer(Some(owner), timer) };
    assert!(CHECK.take().is_none(), "the Win32 dialog was not driven");
    assert!(FOLLOW.take().is_none(), "the result dialog was not driven");
    assert!(MATCHED.get(), "the dialog did not display the approved scope or result");
    result
}

unsafe extern "system" fn click_owned_dialog(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(check) = CHECK.take() else { return };
    let title = wide(check.title);
    let Ok(dialog) = (unsafe { FindWindowW(w!("#32770"), title.as_pcwstr()) }) else {
        CHECK.set(Some(check));
        return;
    };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        CHECK.set(Some(check));
        return;
    }
    let Ok(button) = (unsafe { GetDlgItem(Some(dialog), check.button) }) else {
        CHECK.set(Some(check));
        return;
    };
    let caption = window_text(dialog);
    let mut body = String::new();
    let mut child = unsafe { GetWindow(dialog, GW_CHILD) };
    while let Ok(control) = child {
        body.push_str(&window_text(control));
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    const DM_GETDEFID: u32 = 0x0400;
    let default_id = unsafe { SendMessageW(dialog, DM_GETDEFID, None, None) }.0 as u16;
    DEFAULT_CANCEL.set(default_id == IDCANCEL.0 as u16);
    let matched = caption == check.title && check.fragments.iter().all(|fragment| body.contains(fragment));
    MATCHED.set(MATCHED.get() && matched);
    if let Some(next) = FOLLOW.take() {
        CHECK.set(Some(next));
    } else {
        let _ = unsafe { KillTimer(Some(owner), timer) };
    }
    println!("{}: inspected native controls and pressed button {}", check.title, check.button);
    let _ = unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(check.button as usize), LPARAM(button.0 as isize)) };
}

fn window_text(window: HWND) -> String {
    let mut text = [0; 1024];
    let count = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..count.max(0) as usize])
}

pub(super) fn verify(owner: HWND, preview: &RefCell<Preview>) {
    let approval = |button| DialogCheck {
        title: "문서 읽기 승인",
        fragments: &["구역 1", "문단 1", "0..3", "최대 8회", "읽기 전용", "승인🧩"],
        button,
    };
    assert!(drive(owner, approval(IDCANCEL.0), || confirm(owner, preview)).is_none());
    assert!(DEFAULT_CANCEL.get(), "approval must default to cancel");
    let mut wire = drive(owner, approval(IDOK.0), || confirm(owner, preview)).unwrap();
    assert!(DEFAULT_CANCEL.get());
    let cancelled = AtomicBool::new(false);
    let step = |wire: &mut ApprovedLocalWire, reply: Value| {
        wire.step(&preview.borrow(), &cancelled, |_| Ok(serde_json::to_vec(&reply).unwrap()))
    };
    assert_eq!(step(&mut wire, json!({"action":"list","section":0,"offset":0})), Ok(Progress::AwaitingAction));
    assert_eq!(step(&mut wire, json!({"action":"read","paragraph":{"section":0,"index":0},"start":0,"count":3})), Ok(Progress::AwaitingAction));
    let mut result = String::new();
    assert_eq!(wire.step(&preview.borrow(), &cancelled, |request| {
        let observed: Value = serde_json::from_slice(request).unwrap();
        result = observed["observation"]["text"].as_str().unwrap().to_owned();
        Ok(br#"{"action":"complete"}"#.to_vec())
    }), Ok(Progress::Confirmed));
    assert_eq!(result, "승인🧩");
    drive(owner, DialogCheck { title: "문서 읽기 결과", fragments: &["승인🧩"], button: IDOK.0 }, || {
        assert_eq!(unsafe { MessageBoxW(Some(owner), wide(&result).as_pcwstr(), w!("문서 읽기 결과"),
            MB_OKCANCEL | MB_DEFBUTTON2) }, IDOK);
    });
}

pub(super) fn verify_command(owner: HWND, invoke: impl Fn()) {
    let approval = |button| DialogCheck {
        title: "문서 읽기 승인",
        fragments: &["구역 1", "문단 1", "0..3", "최대 1회", "읽기 전용", "승인🧩"],
        button,
    };
    drive(owner, approval(IDCANCEL.0), &invoke);
    assert!(DEFAULT_CANCEL.get());
    FOLLOW.set(Some(DialogCheck { title: "문서 읽기 결과", fragments: &["승인🧩"], button: IDOK.0 }));
    drive(owner, approval(IDOK.0), &invoke);
    drive(owner, approval(IDCANCEL.0), invoke);
    assert!(DEFAULT_CANCEL.get());
}
