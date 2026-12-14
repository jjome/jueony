use std::{cell::{Cell, RefCell}, path::PathBuf};

use jueony_editor_native::{DocumentFormat, Paragraph, ParagraphAlignment};
use windows::{
    Win32::{
        Foundation::{HANDLE, LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{VK_RETURN, VK_UP},
            WindowsAndMessaging::{
                FindWindowExW, GetDlgItem, GetDlgItemTextW, GetWindow, GetWindowLongPtrW, GWLP_USERDATA,
                GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK, KillTimer, PostMessageW, SW_SHOWNOACTIVATE,
                SendMessageW, SetTimer, ShowWindow, WM_CANCELMODE, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_KEYDOWN,
            },
        },
    },
    core::w,
};

use crate::{
    preview::body_font_menu::DECLARATION_POPUP_ANCHOR,
    profile_directory::MACRO_TEST_PROFILE,
    window::{
        HWND, MenuCommand, Window, WindowState, on_test_desktop,
        window_body_font::tests::send_command,
    },
};

#[derive(Clone, Copy, Debug)]
enum Answer {
    Cancel,
    Approve,
    SwitchTab,
    ChangeRevision,
    ChangeHeaderRevision { style: u8, alignment: ParagraphAlignment },
    ChangeFootnoteRevision { style: u8, alignment: ParagraphAlignment },
}

#[derive(Clone, Copy)]
struct Driver {
    answer: Answer,
    phase: u8,
    ticks: u8,
    rows_from_end: usize,
    changed_target: bool,
}

thread_local! {
    static DRIVER: Cell<Option<Driver>> = const { Cell::new(None) };
    static COMPARISON: RefCell<Option<(Option<String>, Option<String>)>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(mut test) = DRIVER.get() else { return };
    if test.phase == 3 { return; }
    test.ticks = test.ticks.saturating_add(1);
    if test.ticks >= 40 {
        DRIVER.set(Some(test));
        if let Ok(popup) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) } {
            if unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner) {
                unsafe { SendMessageW(popup, WM_CLOSE, None, None); }
            }
        }
        unsafe { SendMessageW(owner, WM_CANCELMODE, None, None); }
        return;
    }
    if test.phase < 2 {
        if DECLARATION_POPUP_ANCHOR.take().is_some_and(|(window, _, _)| window == owner) {
            test.phase += 1;
            DRIVER.set(Some(test));
            if test.phase == 1 {
                for key in std::iter::repeat_n(VK_UP, test.rows_from_end).chain([VK_RETURN]) {
                    let _ = unsafe { PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(1)) };
                }
            } else {
                // The declaration popup assigns the center row the &2 mnemonic.
                let _ = unsafe { PostMessageW(Some(owner), WM_CHAR, WPARAM(usize::from(b'2')), LPARAM(1)) };
            }
        } else {
            DRIVER.set(Some(test));
        }
        return;
    }
    DRIVER.set(Some(test));
    let dialog = unsafe { FindWindowExW(None, None, w!("#32770"), w!("문단 스타일 정의 정렬 변경 확인")) }.ok();
    let Some(dialog) = dialog.filter(|dialog| unsafe { GetWindow(*dialog, GW_OWNER) }.ok() == Some(owner)) else { return };
    let text = |id| {
        unsafe { GetDlgItem(Some(dialog), id) }.ok()?;
        let mut buf = [0; 128];
        let len = unsafe { GetDlgItemTextW(dialog, id, &mut buf) } as usize;
        Some(String::from_utf16_lossy(&buf[..len]))
    };
    // AgentEdit's EDIT_BEFORE and EDIT_AFTER controls, shared by this confirmation.
    COMPARISON.replace(Some((text(108), text(109))));
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    test.changed_target = state.is_some_and(|state| match test.answer {
        Answer::SwitchTab => {
            let previous = state.active_document_tab();
            state.change_tab_during_test_prompt(owner);
            state.active_document_tab() != previous
        }
        Answer::ChangeRevision => {
            let mut preview = state.preview.borrow_mut();
            let previous = preview.page_with_version().map(|(version, _)| version);
            preview.insert_character('x') && preview.page_with_version().map(|(version, _)| version) != previous
        }
        Answer::ChangeHeaderRevision { style, alignment } => {
            let mut preview = state.preview.borrow_mut();
            let Some((version, _)) = preview.page_with_version() else { return false };
            let Ok((shape, _, target)) = preview.header_style_alignment(version, style) else { return false };
            preview.set_header_style_alignment(version, target, style, shape, alignment) == Ok(true)
                && preview.page_with_version().is_some_and(|(current, _)| current.revision == version.revision + 1)
        }
        Answer::ChangeFootnoteRevision { style, alignment } => {
            let mut preview = state.preview.borrow_mut();
            let Some((version, _)) = preview.page_with_version() else { return false };
            let Ok((page, target)) = preview.footnote_style_alignment(version, style) else { return false };
            preview.set_footnote_style_alignment(version, page, target, alignment) == Ok(true)
                && preview.page_with_version().is_some_and(|(current, _)| current.revision == version.revision + 1)
        }
        _ => true,
    });
    test.phase = 3;
    DRIVER.set(Some(test));
    let button = if matches!(test.answer, Answer::Cancel) { IDCANCEL } else { IDOK };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

fn review(hwnd: HWND, answer: Answer, rows_from_end: usize, before: &str, after: &str) {
    DECLARATION_POPUP_ANCHOR.take();
    COMPARISON.take();
    DRIVER.set(Some(Driver { answer, phase: 0, ticks: 0, rows_from_end, changed_target: false }));
    assert_ne!(unsafe { SetTimer(Some(hwnd), 873, 100, Some(drive)) }, 0);
    send_command(hwnd, MenuCommand::ParagraphStyleAlignment);
    let _ = unsafe { KillTimer(Some(hwnd), 873) };
    let result = DRIVER.take().unwrap();
    assert_eq!(result.phase, 3, "{answer:?}: expected two owned popups and an owned approval");
    let (actual_before, actual_after) = COMPARISON.take().unwrap();
    assert_eq!(actual_before.as_deref(), Some(before), "{answer:?}: before control 108 / selected style");
    assert_eq!(actual_after.as_deref(), Some(after), "{answer:?}: after control 109 / selected alignment");
    assert!(result.changed_target, "{answer:?}: target mutation hook did not reach the expected state");
}

#[test]
#[ignore = "requires generated stored-row fixtures and a separate isolated Win32 process"]
fn g039_native_style_alignment_hwp() {
    on_test_desktop("G039StyleAlignmentHwp", |desktop| exercise(desktop, "hwp", DocumentFormat::Hwp, Fixture::Body));
}

#[test]
#[ignore = "requires generated stored-row fixtures and a separate isolated Win32 process"]
fn g039_native_style_alignment_hwpx() {
    on_test_desktop("G039StyleAlignmentHwpx", |desktop| exercise(desktop, "hwpx", DocumentFormat::Hwpx, Fixture::Body));
}

#[test]
#[ignore = "requires generated header fixtures and a separate isolated Win32 process"]
fn g039_native_header_style_alignment_hwp() {
    on_test_desktop("G039HeaderHwp", |desktop| exercise(desktop, "hwp", DocumentFormat::Hwp, Fixture::Header));
}

#[test]
#[ignore = "requires generated header fixtures and a separate isolated Win32 process"]
fn g039_native_header_style_alignment_hwpx() {
    on_test_desktop("G039HeaderHwpx", |desktop| exercise(desktop, "hwpx", DocumentFormat::Hwpx, Fixture::Header));
}

#[test]
#[ignore = "requires generated footnote fixtures and a separate isolated Win32 process"]
fn g039_native_footnote_style_alignment_hwp() {
    on_test_desktop("G039FootnoteHwp", |desktop| exercise(desktop, "hwp", DocumentFormat::Hwp, Fixture::Footnote));
}

#[test]
#[ignore = "requires generated footnote fixtures and a separate isolated Win32 process"]
fn g039_native_footnote_style_alignment_hwpx() {
    on_test_desktop("G039FootnoteHwpx", |desktop| exercise(desktop, "hwpx", DocumentFormat::Hwpx, Fixture::Footnote));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixture { Body, Header, Footnote }

fn exercise(desktop: usize, extension: &str, format: DocumentFormat, story: Fixture) {
    let header = story == Fixture::Header;
    let footnote = story == Fixture::Footnote;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
    let fixtures = PathBuf::from(std::env::var_os("JUEONY_G039_SYNTHETIC_FIXTURES").unwrap());
    let (fixture, name, owner, body_text) = match story {
        Fixture::Body => ("source", "검증 스타일", "", "첫째"),
        Fixture::Header => ("header", "G039 직속 홀수", "1구역 홀수 쪽 머리말 · ", "본문"),
        Fixture::Footnote => ("footnote", "G039 직속 각주", "1쪽 본문 1문단 각주 · ", "앞😀본문"),
    };
    let bytes = std::fs::read(fixtures.join(format!("{fixture}.{extension}"))).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
    let input = scratch.path().join(format!("input.{extension}"));
    let peer = scratch.path().join(format!("peer.{extension}"));
    std::fs::write(&input, &bytes).unwrap();
    std::fs::write(&peer, &bytes).unwrap();

    let mut reader = jueony_editor_native::open();
    let original = reader.open_document(&bytes).unwrap();
    let declarations = reader.paragraph_style_declarations(original).unwrap();
    let editable: Vec<_> = declarations.iter().filter(|(id, _)| *id != 0).collect();
    let selected = editable.iter().position(|(_, label)| label == name).unwrap();
    let style = editable[selected].0;
    let rows_from_end = editable.len() - selected;
    let first = Paragraph { section: 0, index: 0 };
    let second = Paragraph { index: 1, ..first };
    let third = Paragraph { index: 2, ..first };
    let header_owner = if header {
        reader.direct_page_header_footer(original, 0, jueony_editor_native::HeaderFooterKind::Header)
            .unwrap()
    } else {
        None
    };
    assert_eq!(header_owner.is_some(), header);
    let footnote_owner = footnote.then(|| reader.page_direct_footnote_style_alignment(original, 0, style).unwrap());
    let initial = match (header_owner, footnote_owner) {
        (Some(address), _) => reader.direct_odd_header_style_alignment(original, address, style).unwrap().1,
        (_, Some(note)) => note.alignment,
        _ => reader.paragraph_alignment(original, first).unwrap(),
    };
    assert_ne!(initial, ParagraphAlignment::Center);
    let expected_before = format!("{owner}{name} (#{style}) · {}", super::style_alignment_label(initial));
    let expected_after = format!("{owner}{name} (#{style}) · 가운데");
    let typed_text = format!("x{body_text}");
    let projected_text = |editor: &jueony_editor_native::Jueony, version| {
        let mut pages = editor.page_layout(version, 0..1).unwrap().pages;
        let mut text = std::mem::take(&mut pages[0].text);
        for run in &mut text { run.bounds.x = 0.0; }
        text
    };
    let original_footnote = footnote_owner.map(|note| (
        reader.body_note_text(original, note.address).unwrap().to_owned(),
        projected_text(&reader, original),
    ));

    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    state.open_document_path(hwnd, input.clone());
    let tab = state.active_document_tab().unwrap();
    assert!(state.create_document_tab(hwnd, Some(peer.clone())));
    let peer_tab = state.active_document_tab().unwrap();
    assert_ne!(tab, peer_tab);
    state.cycle_document_tab(hwnd, false);
    assert_eq!(state.active_document_tab(), Some(tab));

    let version = || state.preview.borrow().page_with_version().unwrap().0;
    let verify_saved = |saved_path, expected: ParagraphAlignment, first_text: &str| {
        let mut editor = jueony_editor_native::open();
        let saved = editor.open_file(saved_path).unwrap();
        assert_eq!(editor.paragraph_style_declarations(saved).unwrap(), declarations);
        assert_eq!(editor.paragraph(saved, first), Ok(first_text));
        if let Some(address) = header_owner {
            assert_eq!(editor.header_footer_text(saved, address), Ok("합성 머리말"));
            assert_eq!(editor.header_footer_alignment(saved, address), Ok(expected));
            assert_eq!(editor.header_footer_bold(saved, address), Ok(true));
        } else if let Some(before) = footnote_owner {
            let (text, runs) = original_footnote.as_ref().unwrap();
            let actual = editor.page_direct_footnote_style_alignment(saved, 0, style).unwrap();
            assert_eq!((actual.address, actual.marker, actual.style), (before.address, before.marker, before.style));
            assert_eq!(actual.alignment, expected);
            assert_eq!(editor.body_note_text(saved, actual.address), Ok(text.as_str()));
            assert_eq!(&projected_text(&editor, saved), runs);
        } else {
            assert_eq!(editor.paragraph_style(saved, first), Ok(style));
            assert_eq!(editor.paragraph_alignment(saved, first), Ok(expected));
            assert_eq!(editor.paragraph_alignment(saved, second), Ok(ParagraphAlignment::Right));
            assert_eq!(editor.paragraph_alignment(saved, third), Ok(initial));
        }
    };

    let verify = |label: &str, expected: ParagraphAlignment, first_text: &str| {
        let saved_path = scratch.path().join(format!("{label}.{extension}"));
        let serialized = state.preview.borrow().serialize_for_page_approval_test(format);
        std::fs::write(&saved_path, serialized).unwrap();
        verify_saved(saved_path, expected, first_text);
    };
    let run = |answer| review(hwnd, answer, rows_from_end, &expected_before, &expected_after);
    let before = version();
    run(Answer::Cancel);
    assert_eq!(version(), before);
    run(Answer::SwitchTab);
    assert_eq!(state.active_document_tab(), Some(peer_tab));
    verify("peer-after-stale", initial, body_text);
    state.cycle_document_tab(hwnd, false);
    assert_eq!(version(), before);
    send_command(hwnd, MenuCommand::Undo);
    assert_eq!(version(), before);

    if header || footnote {
        let independent = if initial == ParagraphAlignment::Right {
            ParagraphAlignment::Left
        } else {
            ParagraphAlignment::Right
        };
        run(if header {
            Answer::ChangeHeaderRevision { style, alignment: independent }
        } else {
            Answer::ChangeFootnoteRevision { style, alignment: independent }
        });
        assert_eq!(version().revision, before.revision + 1);
        verify("late-story-edit-only", independent, body_text);
    } else {
        run(Answer::ChangeRevision);
        assert_eq!(version().revision, before.revision + 1);
        verify("late-typing-only", initial, &typed_text);
    }
    send_command(hwnd, MenuCommand::Undo);
    verify("undo-independent-edit", initial, body_text);
    let after_independent_undo = version();
    send_command(hwnd, MenuCommand::Undo);
    assert_eq!(version(), after_independent_undo);
    let before_apply = version();
    run(Answer::Approve);
    assert_eq!(version().revision, before_apply.revision + 1);
    verify("applied", ParagraphAlignment::Center, body_text);
    send_command(hwnd, MenuCommand::Undo);
    verify("undone", initial, body_text);
    let undone = version();
    send_command(hwnd, MenuCommand::Undo);
    assert_eq!(version(), undone);
    send_command(hwnd, MenuCommand::Redo);
    verify("redone", ParagraphAlignment::Center, body_text);

    if story != Fixture::Body {
        let copy = scratch.path().join(format!("{fixture}-menu-save.{extension}"));
        crate::file_dialog::modal_test::FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
        send_command(hwnd, MenuCommand::SaveAs);
        assert!(crate::file_dialog::modal_test::FORM_SAVE_REQUEST.take().is_none());
        verify_saved(copy, ParagraphAlignment::Center, body_text);
    }
    assert_eq!(std::fs::read(input).unwrap(), bytes);
    assert_eq!(std::fs::read(peer).unwrap(), bytes);
}

#[test]
#[ignore = "requires generated nested fixtures and an isolated Win32 process"]
fn g039_native_nested_style_alignment_hwp() {
    on_test_desktop("G039NestedHwp", |desktop| exercise_nested(desktop, "hwp"));
}

#[test]
#[ignore = "requires generated nested fixtures and an isolated Win32 process"]
fn g039_native_nested_style_alignment_hwpx() {
    on_test_desktop("G039NestedHwpx", |desktop| exercise_nested(desktop, "hwpx"));
}

fn exercise_nested(desktop: usize, extension: &str) {
    use jueony_editor_native::{CellPathStep, NestedCellAddress, view_preferences::{
        CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner,
    }};
    use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP};
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
    let fixtures = PathBuf::from(std::env::var_os("JUEONY_G039_SYNTHETIC_FIXTURES").unwrap());
    let bytes = std::fs::read(fixtures.join(format!("nested.{extension}"))).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    super::STYLE_TEST_ANCHOR.set(Some(super::POINT { x: 64, y: 64 }));
    let input = scratch.path().join(format!("nested-input.{extension}"));
    let peer = scratch.path().join(format!("nested-peer.{extension}"));
    std::fs::write(&input, &bytes).unwrap();
    std::fs::write(&peer, &bytes).unwrap();
    let mut editor = jueony_editor_native::open();
    let original = editor.open_document(&bytes).unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let root = editor.tables(original, anchor).unwrap()[0];
    let cell = CellCoordinate { row: 0, column: 0 };
    let table = CellTablePath::new(root, &[NestedTableOwner { cell, paragraph: 0, control: 0 }]).unwrap();
    let location = CellViewLocation::Caret { cell, paragraph: 0, byte: 0 };
    let outer = CellPathStep { control: root.control, row: 0, column: 0, paragraph: 0 };
    let inner = CellPathStep { control: 0, ..outer };
    let target = NestedCellAddress { anchor, path: vec![outer, inner] };
    let mut neighbor = target.clone();
    neighbor.path[1].column = 1;
    let declarations = editor.paragraph_style_declarations(original).unwrap();
    let editable: Vec<_> = declarations.iter().filter(|(id, _)| *id != 0).collect();
    let row = editable.iter().position(|(_, name)| name == "G039 중첩 상속").unwrap();
    let style = editable[row].0;
    let (_, initial) = editor.nested_leaf_style_alignment(original, &target, style).unwrap();
    assert_ne!(initial, ParagraphAlignment::Center);
    let label = |value| format!("바깥 셀 1행 1열 · 중첩 셀 1행 1열 · G039 중첩 상속 (#{style}) · {}", super::style_alignment_label(value));

    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    state.open_document_path(hwnd, input.clone());
    let tab = state.active_document_tab().unwrap();
    assert!(state.create_document_tab(hwnd, Some(peer.clone())));
    let peer_tab = state.active_document_tab().unwrap();
    state.cycle_document_tab(hwnd, false);
    assert_eq!(state.active_document_tab(), Some(tab));
    let focus = || {
        let caret = editor.cell_view_resolver(original).unwrap().caret(&table, location).unwrap();
        let (width, height) = state.document_viewport(hwnd).unwrap();
        let page = state.view.get().page(width, height, state.preview.borrow().sheet());
        let scale = f64::from(crate::window::dpi(hwnd)) / 96.0;
        let x = ((f64::from(page.left) + (caret.x + 1.0) * f64::from(page.zoom)) * scale).round() as u16
            + state.document_client_left(hwnd) as u16;
        let y = ((f64::from(page.top) + (caret.y + caret.height / 2.0) * f64::from(page.zoom)) * scale).round() as u16
            + state.tab_height.get() as u16;
        let at = LPARAM(((y as isize) << 16) | x as isize);
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(at));
            SendMessageW(hwnd, WM_LBUTTONUP, None, Some(at));
        }
        assert!(state.preview.borrow().cell_view_active());
    };
    let version = || state.preview.borrow().page_with_version().unwrap().0;
    let run = |answer| review(hwnd, answer, editable.len() - row, &label(initial), &label(ParagraphAlignment::Center));
    let format = if extension == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
    let verify = |bytes: &[u8], alignment| {
        let mut reopened = jueony_editor_native::open();
        let saved = reopened.open_document(bytes).unwrap();
        assert_eq!(reopened.nested_leaf_style_alignment(saved, &target, style).unwrap().1, alignment);
        assert_eq!(reopened.nested_cell_text(saved, &target), Ok("한📝한"));
        assert_eq!(reopened.nested_cell_text(saved, &neighbor), Ok("한📝"));
        let mut protected = target.clone();
        protected.path[0].column = 1;
        assert!(reopened.nested_leaf_style_alignment(saved, &protected, style).is_err());
    };
    let check = |alignment| verify(&state.preview.borrow().serialize_for_page_approval_test(format), alignment);
    focus();
    let before = version();
    run(Answer::Cancel);
    assert_eq!(version(), before);
    run(Answer::SwitchTab);
    assert_eq!(state.active_document_tab(), Some(peer_tab));
    check(initial);
    state.cycle_document_tab(hwnd, false);
    assert_eq!(version(), before);
    send_command(hwnd, MenuCommand::Undo);
    assert_eq!(version(), before);
    focus();
    run(Answer::Approve);
    assert_eq!(version().revision, before.revision + 1);
    check(ParagraphAlignment::Center);
    send_command(hwnd, MenuCommand::Undo);
    check(initial);
    let undone = version();
    send_command(hwnd, MenuCommand::Undo);
    assert_eq!(version(), undone);
    send_command(hwnd, MenuCommand::Redo);
    check(ParagraphAlignment::Center);
    let save = scratch.path().join(format!("nested-saved.{extension}"));
    crate::file_dialog::modal_test::FORM_SAVE_REQUEST.set(Some((save.clone(), false)));
    send_command(hwnd, MenuCommand::SaveAs);
    assert!(crate::file_dialog::modal_test::FORM_SAVE_REQUEST.take().is_none());
    verify(&std::fs::read(save).unwrap(), ParagraphAlignment::Center);
    assert_eq!(std::fs::read(input).unwrap(), bytes);
    assert_eq!(std::fs::read(peer).unwrap(), bytes);
}
