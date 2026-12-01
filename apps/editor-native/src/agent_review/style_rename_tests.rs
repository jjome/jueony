use super::*;
use super::style_rename::RenameReview;
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::Paragraph;

#[cfg(feature = "native-isolated-desktop-tests")]
fn confirm_in_window(owner: windows::Win32::Foundation::HWND, shown: &AgentReviewText, accept: bool) -> bool {
    use std::cell::RefCell;
    use windows::Win32::{Foundation::{HWND, WPARAM}, UI::WindowsAndMessaging::*};
    thread_local! {
        static ANSWER: RefCell<Option<(String, String, bool)>> = const { RefCell::new(None) };
        static MATCHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    unsafe extern "system" fn answer(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
            return;
        }
        let Some((before, after, accept)) = ANSWER.take() else { return };
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            MATCHED.set([(108, before), (109, after)].into_iter().all(|(id, expected)| {
                let Ok(control) = GetDlgItem(Some(dialog), id) else { return false };
                let mut buffer = vec![0; GetWindowTextLengthW(control).max(0) as usize + 1];
                let length = GetWindowTextW(control, &mut buffer).max(0) as usize;
                String::from_utf16_lossy(&buffer[..length]).replace("\r\n", "\n") == expected
            }));
            let command = if accept { IDOK } else { IDCANCEL };
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
        }
    }
    MATCHED.set(false);
    ANSWER.replace(Some((shown.before.clone(), shown.after.clone(), accept)));
    assert_ne!(unsafe { SetTimer(Some(owner), 991, 10, Some(answer)) }, 0);
    let accepted = crate::model_dialog::confirm_agent_edit(owner, &shown.before, &shown.after).unwrap();
    let _ = unsafe { KillTimer(Some(owner), 991) };
    assert!(MATCHED.get(), "A009 comparison controls must show the complete scope");
    accepted
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn a009_synthetic_style_rename_approval_readback() {
    crate::window::on_test_desktop("A009StyleApproval", |_| {
        crate::window::with_test_editor_window(|hwnd| exercise_style_rename(Some(hwnd), || {}));
    });
}

#[cfg(all(test, not(feature = "native-isolated-desktop-tests")))]
#[test]
fn a009_synthetic_style_rename_approval_readback() {
    exercise_style_rename(None, || {});
}

pub(crate) fn exercise_style_rename(owner: Option<windows::Win32::Foundation::HWND>, propose: impl Fn()) {
    #[cfg(not(feature = "native-isolated-desktop-tests"))]
    let _ = owner;
    use rhwp_wrap::{DocumentFormat as WrapFormat, NewDocument, new_document, open_document};

    let mut seed = open();
    // The pinned wrapper accepts this canonical plain-story profile in both formats.
    let blank = new_document(NewDocument::default()).unwrap().encode(WrapFormat::Hwpx).unwrap();
    let blank = open_document(&blank).unwrap().encode(WrapFormat::Hwpx).unwrap();
    let blank = seed.open_document(&blank).unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph: body, byte: 0 };
    let version = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "한🙂글",
    }).unwrap();
    assert!(matches!(RenameReview::capture(&seed, version, DocumentTabId::new(1).unwrap(), body, "새 이름", DocumentFormat::Hwpx), Err(AgentEditError::ProtectedRange)));
    let (version, id) = seed.create_paragraph_style(version, 0, "검토 이전").unwrap();
    let (version, link) = seed.create_paragraph_style(version, 0, "다른 정의").unwrap();
    let version = seed.set_next_paragraph_style(version, link, id).unwrap();
    let version = seed.set_paragraph_style(version, body, id).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("source.{ext}"));
        let original = seed.encode_document(version, format).unwrap();
        std::fs::write(&path, &original).unwrap();
        let mut editor = open();
        let opened = editor.open_file(path.clone()).unwrap();
        let before = Sha256::digest(editor.encode_document(opened, format).unwrap());
        let tab = DocumentTabId::new(1).unwrap();
        let capture = || RenameReview::capture(&editor, opened, tab, body, "검토 이후", format).unwrap();
        let (review, shown) = capture();
        assert_eq!(shown.changed, 1);
        // N029: the structure unit shows the old and new name and starts at the name line it was written with.
        let units = review.structure_units();
        let [unit] = units.as_slice() else { panic!("{units:?}") };
        assert_eq!(unit.operation, crate::review_structure::StructureOperation::Replace);
        assert_eq!((unit.location.clone(), unit.before.as_str(), unit.after.as_str()),
            (format!("스타일 ID {id}"), "이름: 검토 이전", "이름: 검토 이후"));
        let utf16_at = |text: &str, needle: &str| text[..text.find(needle).unwrap()].encode_utf16().count();
        assert_eq!((unit.before_at.start, unit.after_at.start),
            (utf16_at(&shown.before, "이름: 검토 이전"), utf16_at(&shown.after, "이름: 검토 이후")));
        assert!(shown.before.contains("검토 이전"));
        assert!(shown.after.contains("검토 이후"));
        assert!(shown.after.contains(&format!("스타일 ID {id}")));
        assert!(shown.after.contains("구역 1 문단 1"));
        assert!(shown.after.lines().nth(2).unwrap().ends_with(&link.to_string()));
        assert!(RenameReview::capture(&editor, opened, tab, body, "다른 정의", format).is_err());
        assert!(RenameReview::capture(&editor, opened, tab, body, "검토 이전", format).is_err());
        assert!(RenameReview::capture(&editor, opened, tab, body, "Normal", format).is_err());
        assert!(RenameReview::capture(&editor, opened, tab, body, "두\n줄", format).is_err());
        let stale = capture().0.approve("검토 이후").unwrap();
        let mut other = open();
        let other_version = other.open_document(&original).unwrap();
        assert_eq!(capture().0.approve("검토 이후").unwrap().apply(&mut other, other_version, tab), Err(AgentEditError::StaleDocument));
        let (cancelled, _cancel_text) = capture();
        #[cfg(feature = "native-isolated-desktop-tests")]
        if let Some(owner) = owner {
            propose();
            assert!(!confirm_in_window(owner, &_cancel_text, false));
            propose();
            assert!(confirm_in_window(owner, &shown, true));
        }
        drop(cancelled);
        assert!(matches!(capture().0.approve("다른 새 이름"), Err(AgentEditError::ChangedContext)));
        let wrong_tab = capture().0.approve("검토 이후").unwrap();
        assert_eq!(wrong_tab.apply(&mut editor, opened, DocumentTabId::new(2).unwrap()), Err(AgentEditError::ChangedContext));
        assert_eq!(Sha256::digest(editor.encode_document(opened, format).unwrap()), before);
        let applied = review.approve("검토 이후").unwrap().apply(&mut editor, opened, tab).unwrap();
        assert_eq!(applied.revision, opened.revision + 1);
        assert_eq!(stale.apply(&mut editor, applied, tab), Err(AgentEditError::StaleRevision));
        assert_eq!(editor.paragraph(applied, body), Ok("한🙂글"));
        assert_eq!(editor.paragraph_style(applied, body), Ok(id));
        assert_eq!(editor.next_paragraph_style(applied, link), Ok(Some(id)));
        let undone = editor.undo(applied).unwrap();
        assert_eq!(Sha256::digest(editor.encode_document(undone, format).unwrap()), before);
        assert_eq!(std::fs::read(path).unwrap(), original);
        let table = editor.insert_table(undone, at, 1, 1).unwrap();
        assert!(RenameReview::capture(&editor, table, tab, body, "검토 이후", format).is_err());
    }
}
