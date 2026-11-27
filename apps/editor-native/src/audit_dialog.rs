use jueony_editor_native::layout_audit::projected_cells::{Kind, Report};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::{Error, PCWSTR},
};

const LIST: i32 = 440;
const CANCELLED: isize = 1;
const SELECTED: isize = 2;

pub(super) fn choose(hwnd: HWND, report: &Report) -> windows::core::Result<Option<usize>> {
    let mut labels = Vec::new();
    for issue in &report.issues {
        let cell = &issue.cell;
        let kind = match &issue.kind {
            Kind::Overlap { .. } => "셀 겹침",
            Kind::TextOutside { .. } => "글줄 넘침",
            Kind::RepeatedTitleOutside { .. } => "반복 제목행 글줄 넘침 (읽기 전용)",
        };
        let label = format!("{}쪽 · {} · {}행 {}열 · 중첩 {}",
            issue.page_index + 1, kind, cell.rows.start + 1, cell.columns.start + 1,
            cell.owner.ancestors.len());
        labels.push(label.encode_utf16().chain([0]).collect::<Vec<_>>());
    }
    for (page, caption) in &report.right_captions {
        let label = if caption.owner.ancestors.is_empty() { "오른쪽 표 캡션이 종이 밖으로 넘침" }
            else { "오른쪽 중첩 표 캡션이 부모 셀 밖으로 넘침" };
        labels.push(format!("{}쪽 · {label}", page + 1)
            .encode_utf16().chain([0]).collect());
    }
    for (page, _) in &report.right_text_boxes {
        labels.push(format!("{}쪽 · 본문 글상자의 글줄이 종이 오른쪽으로 넘침", page + 1)
            .encode_utf16().chain([0]).collect());
    }
    let template = template(if report.limited { "표 셀 검사 (일부만 검사됨)" } else { "표 셀 검사" });
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let result = unsafe { DialogBoxIndirectParamW(
        Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(hwnd), Some(dialog),
        LPARAM((&labels as *const Vec<Vec<u16>>) as isize),
    ) };
    match result {
        CANCELLED => Ok(None),
        result if result >= SELECTED && (result - SELECTED) < labels.len() as isize =>
            Ok(Some((result - SELECTED) as usize)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            let labels = unsafe { &*(lparam.0 as *const Vec<Vec<u16>>) };
            if let Ok(list) = unsafe { GetDlgItem(Some(hwnd), LIST) } {
                for label in labels {
                    unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))); }
                }
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None); }
                1
            } else {
                let _ = unsafe { EndDialog(hwnd, CANCELLED) };
                0
            }
        }
        WM_COMMAND => {
            let id = wparam.0 as u16 as i32;
            if id == IDCANCEL.0 {
                let _ = unsafe { EndDialog(hwnd, CANCELLED) };
                return 1;
            }
            if id == IDOK.0 || (id == LIST && (wparam.0 >> 16) as u32 == LBN_DBLCLK) {
                if let Ok(list) = unsafe { GetDlgItem(Some(hwnd), LIST) } {
                    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                    if row >= 0 { let _ = unsafe { EndDialog(hwnd, SELECTED + row) }; }
                }
                return 1;
            }
            0
        }
        WM_CLOSE => {
            let _ = unsafe { EndDialog(hwnd, CANCELLED) };
            1
        }
        _ => 0,
    }
}

fn template(title: &str) -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut words = vec![style as u16, (style >> 16) as u16, 0, 0, 3, 0, 0, 250, 148, 0, 0];
    words.extend(title.encode_utf16().chain([0, 9]));
    words.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, label) in [
        (LIST as u16, 0x0083, [8, 8, 234, 108], (WS_TABSTOP | WS_BORDER | WS_VSCROLL).0 | LBS_NOTIFY as u32, ""),
        (IDOK.0 as u16, 0x0080, [130, 122, 54, 17], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "이동"),
        (IDCANCEL.0 as u16, 0x0080, [188, 122, 54, 17], WS_TABSTOP.0, "닫기"),
    ] {
        if words.len() % 2 != 0 { words.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(bounds);
        words.extend([id, 0xffff, class]);
        words.extend(label.encode_utf16().chain([0, 0]));
    }
    words.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16)).collect()
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::layout_audit::projected_cells::{Cell, Issue};
    use jueony_editor_native::{PageRect, Paragraph, layout_audit::projected_cells::TableOwner};
    use windows::core::w;
    use std::{cell::RefCell, path::PathBuf};

    mod fixture {
        use jueony_editor_native as api;
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
    }

    struct AuditClick {
        state: *const super::super::WindowState,
        reopen: Option<PathBuf>,
        replace_binding: Option<PathBuf>,
        next_page: bool,
        previous_page: bool,
        row: usize,
        label: Option<String>,
    }

    thread_local! {
        static AUDIT_CLICK: RefCell<Option<AuditClick>> = const { RefCell::new(None) };
    }

    #[test]
    fn native_g125_audit_menu_follows_only_current_ordinary_cell() {
        use super::super::{MenuCommand, Window};
        use jueony_editor_native::DocumentFormat;
        super::super::on_test_desktop("AuditOrdinaryCell", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
            };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for narrow in 0..2 {
                    let (bytes, _) = fixture::ordinary_two_page_seed(narrow, format);
                    let path = dir.path().join(format!("page-{narrow}.{ext}"));
                    std::fs::write(&path, &bytes).unwrap();
                    state.open_document_path(hwnd, path.clone());
                    if narrow == 1 {
                        command(MenuCommand::AuditCells);
                        assert_eq!(state.preview.borrow().notice(), Some("이 쪽에서 표 셀 문제가 없습니다."));
                        command(MenuCommand::NextPage);
                    }
                    let before = state.preview.borrow().page_with_version().unwrap().0;
                    assert_eq!(state.preview.borrow().page().unwrap().index, narrow as u32);
                    let agent = state.preview.borrow().capture_agent_layout_audit(narrow as u32..narrow as u32 + 1).unwrap();
                    let agent_report = state.preview.borrow().read_agent_layout_audit(&agent).unwrap();
                    assert_eq!(agent_report.cells.len(), 1);
                    for stale in [false, true] {
                        AUDIT_CLICK.replace(Some(AuditClick {
                            state: state.as_ref(), reopen: stale.then(|| path.clone()), replace_binding: None, previous_page: false, next_page: false, row: 0, label: None,
                        }));
                        assert_ne!(unsafe { SetTimer(Some(hwnd), 417, 25, Some(click_audit_row)) }, 0);
                        command(MenuCommand::AuditCells);
                        let _ = unsafe { KillTimer(Some(hwnd), 417) };
                        assert_eq!(AUDIT_CLICK.take().unwrap().label, Some(format!("{}쪽 · 글줄 넘침 · 1행 1열 · 중첩 0", narrow + 1)));
                        if stale {
                            assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 검사 위치를 확인할 수 없습니다."));
                        } else {
                            let caret = state.preview.borrow().cell_view_overlay().0.unwrap();
                            assert_eq!(caret.page_index, narrow as u32);
                            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                        }
                        let version = state.preview.borrow().page_with_version().unwrap().0;
                        command(MenuCommand::Undo);
                        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
                        assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    }
                    println!("{ext}/{}: real audit menu follows the visible cell, rejects changed document, Agent read agrees; no edit", narrow + 1);
                }
            }
        });
    }

    #[test]
    fn native_g125_right_caption_menu_reveals_visible_start_without_edit() {
        use super::super::{MenuCommand, Window};
        use jueony_editor_native::DocumentFormat;
        mod caption_fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/right_caption_audit_fixture.rs"));
        }
        super::super::on_test_desktop("AuditRightCaption", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let audit = || unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::AuditCells as usize)), None) };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (gap, positive) in [(850, false), (3500, true)] {
                    let version = editor.open_document(&caption_fixture::right_caption(gap)).unwrap();
                    let bytes = editor.encode_document(version, format).unwrap();
                    let path = dir.path().join(format!("caption-{gap}.{ext}"));
                    std::fs::write(&path, &bytes).unwrap();
                    state.open_document_path(hwnd, path.clone());
                    let before = state.preview.borrow().page_with_version().unwrap().0;
                    let (_, report) = state.preview.borrow().current_cell_audit().unwrap();
                    assert_eq!(report.right_captions.len(), usize::from(positive));
                    assert!(report.issues.is_empty());
                    if positive {
                        for stale in [false, true] {
                            use jueony_editor_native::view_preferences::{ViewPreferences, ZoomPercent};
                            state.view.set(crate::page::View::from_preference(
                                ViewPreferences::Percent(ZoomPercent::new(300).unwrap())));
                            let scroll_before = state.view.get().saved_scroll();
                            AUDIT_CLICK.replace(Some(AuditClick {
                                state: state.as_ref(), reopen: None,
                                replace_binding: stale.then(|| path.clone()), previous_page: false, next_page: false, row: 0, label: None,
                            }));
                            assert_ne!(unsafe { SetTimer(Some(hwnd), 418, 25, Some(click_audit_row)) }, 0);
                            audit();
                            let _ = unsafe { KillTimer(Some(hwnd), 418) };
                            assert_eq!(AUDIT_CLICK.take().unwrap().label.as_deref(),
                                Some("1쪽 · 오른쪽 표 캡션이 종이 밖으로 넘침"));
                            let expected = if stale { "현재 문서에서 검사 위치를 확인할 수 없습니다." }
                                else { "오른쪽 표 캡션의 시작 위치로 이동했습니다." };
                            assert_eq!(state.preview.borrow().notice(), Some(expected));
                            assert!(!state.preview.borrow().cell_view_active());
                            assert_eq!(state.view.get().saved_scroll() == scroll_before, stale);
                        }
                    } else {
                        audit();
                        assert_eq!(state.preview.borrow().notice(), Some("이 쪽에서 표 셀 문제가 없습니다."));
                    }
                    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
                    assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{ext}/{gap}: caption menu result, source and Undo verified");
                }
            }
        });
    }

    #[test]
    fn native_g125_right_text_box_menu_checks_current_target_without_edit() {
        use super::super::{MenuCommand, Window};
        use jueony_editor_native::{DocumentFormat, view_preferences::{ViewPreferences, ZoomPercent}};
        mod box_fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/right_text_box_audit_fixture.rs"));
        }
        super::super::on_test_desktop("AuditRightTextBox", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
            };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (offset, positive) in [(45000, false), (53000, false), (56800, true), (60500, false)] {
                    let version = editor.open_document(&box_fixture::right_text_box(offset)).unwrap();
                    let bytes = editor.encode_document(version, format).unwrap();
                    let path = dir.path().join(format!("box-{offset}.{ext}"));
                    std::fs::write(&path, &bytes).unwrap();
                    state.open_document_path(hwnd, path.clone());
                    let before = state.preview.borrow().page_with_version().unwrap().0;
                    let (_, report) = state.preview.borrow().current_cell_audit().unwrap();
                    assert_eq!(report.right_text_boxes.len(), usize::from(positive), "{ext}/{offset}: {report:?}");
                    assert!(report.issues.is_empty() && report.right_captions.is_empty());
                    if positive {
                        for stale in ["", "page", "editor", "file"] {
                            state.view.set(crate::page::View::from_preference(
                                ViewPreferences::Percent(ZoomPercent::new(300).unwrap())));
                            let scroll_before = state.view.get().saved_scroll();
                            AUDIT_CLICK.replace(Some(AuditClick {
                                state: state.as_ref(), reopen: (stale == "editor").then(|| path.clone()),
                                replace_binding: (stale == "file").then(|| path.clone()),
                                previous_page: false, next_page: stale == "page", row: 0, label: None,
                            }));
                            assert_ne!(unsafe { SetTimer(Some(hwnd), 419, 25, Some(click_audit_row)) }, 0);
                            command(MenuCommand::AuditCells);
                            let _ = unsafe { KillTimer(Some(hwnd), 419) };
                            assert_eq!(AUDIT_CLICK.take().unwrap().label.as_deref(),
                                Some("1쪽 · 본문 글상자의 글줄이 종이 오른쪽으로 넘침"));
                            let expected = if stale.is_empty() { "글상자의 시작 위치로 이동했습니다." }
                                else { "현재 문서에서 검사 위치를 확인할 수 없습니다." };
                            assert_eq!(state.preview.borrow().notice(), Some(expected), "{ext}/{stale}");
                            if stale != "page" {
                                assert_eq!(state.view.get().saved_scroll() == scroll_before, !stale.is_empty());
                            } else {
                                assert_eq!(state.preview.borrow().page().unwrap().index, 1);
                                command(MenuCommand::PreviousPage);
                                assert_eq!(state.preview.borrow().page().unwrap().index, 0);
                            }
                            assert!(!state.preview.borrow().cell_view_active());
                            let version = state.preview.borrow().page_with_version().unwrap().0;
                            if stale.is_empty() { assert_eq!(version, before); }
                            command(MenuCommand::Undo);
                            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
                        }
                    } else {
                        command(MenuCommand::AuditCells);
                        assert_eq!(state.preview.borrow().notice(), Some("이 쪽에서 표 셀 문제가 없습니다."));
                        command(MenuCommand::Undo);
                        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                    }
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{ext}/{offset}: textbox report {positive}, menu and read-only invariants verified");
                }
            }
        });
    }

    #[test]
    fn native_g125_nested_caption_uses_current_parent_without_edit() {
        use super::super::{MenuCommand, Window};
        use jueony_editor_native::{DocumentFormat, view_preferences::{ViewPreferences, ZoomPercent}};
        mod fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
        }
        super::super::on_test_desktop("AuditNestedCaption", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
            };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let version = editor.open_document(&fixture::nested_right_caption(5300, false)).unwrap();
                let bytes = editor.encode_document(version, format).unwrap();
                let path = dir.path().join(format!("nested.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                let before = state.preview.borrow().page_with_version().unwrap().0;
                let (_, report) = state.preview.borrow().current_cell_audit().unwrap();
                let [(_, issue)] = report.right_captions.as_slice() else { panic!("{ext}: {report:?}"); };
                assert_eq!(issue.owner.ancestors.len(), 1);
                assert_eq!(issue.owner.ancestors[0].cell, 0);
                for stale in [false, true] {
                    state.view.set(crate::page::View::from_preference(
                        ViewPreferences::Percent(ZoomPercent::new(300).unwrap())));
                    let scroll_before = state.view.get().saved_scroll();
                    AUDIT_CLICK.replace(Some(AuditClick {
                        state: state.as_ref(), reopen: None, replace_binding: stale.then(|| path.clone()),
                        previous_page: false, next_page: false, row: report.issues.len(), label: None,
                    }));
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 420, 25, Some(click_audit_row)) }, 0);
                    command(MenuCommand::AuditCells);
                    let _ = unsafe { KillTimer(Some(hwnd), 420) };
                    assert_eq!(AUDIT_CLICK.take().unwrap().label.as_deref(),
                        Some("1쪽 · 오른쪽 중첩 표 캡션이 부모 셀 밖으로 넘침"));
                    let expected = if stale { "현재 문서에서 검사 위치를 확인할 수 없습니다." }
                        else { "오른쪽 표 캡션의 시작 위치로 이동했습니다." };
                    assert_eq!(state.preview.borrow().notice(), Some(expected));
                    assert_eq!(state.view.get().saved_scroll() == scroll_before, stale);
                    assert!(!state.preview.borrow().cell_view_active());
                    command(MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
                println!("{ext}: nested parent caption, menu navigation and stale binding verified");
            }
        });
    }

    #[test]
    fn native_g125_repeated_title_scrolls_on_second_page_without_source_focus() {
        use super::super::{MenuCommand, Window};
        use jueony_editor_native::view_preferences::{ViewPreferences, ZoomPercent};
        mod fixture {
            use rhwp_wrap as engine;
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/repeated_title_audit_fixture.rs"));
        }
        super::super::on_test_desktop("AuditRepeatedTitle", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None)
            };
            for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
                for (narrow, repeat, expected) in [(false, true, false), (true, false, false), (true, true, true)] {
                    let bytes = fixture::repeated_title_seed(format, narrow, repeat);
                    let path = dir.path().join(format!("title-{narrow}-{repeat}.{ext}"));
                    std::fs::write(&path, &bytes).unwrap();
                    state.open_document_path(hwnd, path.clone());
                    let before = state.preview.borrow().page_with_version().unwrap().0;
                    let (_, first) = state.preview.borrow().current_cell_audit().unwrap();
                    assert!(first.issues.iter().all(|issue| !matches!(issue.kind, Kind::RepeatedTitleOutside { .. })));
                    command(MenuCommand::NextPage);
                    assert_eq!(state.preview.borrow().page().unwrap().index, 1);
                    let (_, report) = state.preview.borrow().current_cell_audit().unwrap();
                    let row = report.issues.iter().position(|issue| matches!(issue.kind, Kind::RepeatedTitleOutside { .. }));
                    assert_eq!(row.is_some(), expected, "{ext}/{narrow}/{repeat}");
                    if let Some(row) = row {
                        for stale in ["", "page", "file"] {
                            state.view.set(crate::page::View::from_preference(
                                ViewPreferences::Percent(ZoomPercent::new(300).unwrap())));
                            state.change_view(hwnd, |view, width, height, sheet| {
                                view.scroll(0.0, 1000.0, width, height, sheet);
                            });
                            let scroll_before = state.view.get().saved_scroll();
                            AUDIT_CLICK.replace(Some(AuditClick {
                                state: state.as_ref(), reopen: None, replace_binding: (stale == "file").then(|| path.clone()),
                                previous_page: stale == "page", next_page: false, row, label: None,
                            }));
                            assert_ne!(unsafe { SetTimer(Some(hwnd), 421, 25, Some(click_audit_row)) }, 0);
                            command(MenuCommand::AuditCells);
                            let _ = unsafe { KillTimer(Some(hwnd), 421) };
                            assert_eq!(AUDIT_CLICK.take().unwrap().label.as_deref(),
                                Some("2쪽 · 반복 제목행 글줄 넘침 (읽기 전용) · 1행 1열 · 중첩 0"));
                            let expected = if stale.is_empty() { "이 쪽의 반복 제목행 시작 위치를 표시했습니다." }
                                else { "현재 문서에서 검사 위치를 확인할 수 없습니다." };
                            assert_eq!(state.preview.borrow().notice(), Some(expected));
                            assert!(!state.preview.borrow().cell_view_active());
                            let page = state.preview.borrow().page().unwrap().index;
                            if stale == "page" {
                                assert_eq!(page, 0);
                                command(MenuCommand::NextPage);
                            } else {
                                assert_eq!(page, 1);
                                assert_eq!(state.view.get().saved_scroll() == scroll_before, !stale.is_empty());
                            }
                        }
                    }
                    command(MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{ext}/{narrow}/{repeat}: page two repeated title diagnostic = {expected}");
                }
            }
        });
    }

    unsafe extern "system" fn click_audit_row(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        let Ok(list) = (unsafe { GetDlgItem(Some(dialog), LIST) }) else { return };
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let row = AUDIT_CLICK.with_borrow(|click| click.as_ref().unwrap().row);
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
        let mut label = [0_u16; 128];
        let capacity = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(row)), None) }.0;
        let length = if (0..label.len() as isize).contains(&capacity) {
            unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(row)), Some(LPARAM(label.as_mut_ptr() as isize))) }.0
        } else { -1 };
        AUDIT_CLICK.with_borrow_mut(|driver| {
            let driver = driver.as_mut().unwrap();
            if length >= 0 { driver.label = Some(String::from_utf16_lossy(&label[..length as usize])); }
            if let Some(path) = driver.replace_binding.take() {
                let mut displaced = path.as_os_str().to_owned();
                displaced.push(".displaced");
                std::fs::rename(&path, &displaced).unwrap();
                std::fs::copy(displaced, path).unwrap();
            }
            if driver.previous_page {
                unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(super::super::MenuCommand::PreviousPage as usize)), None) };
            }
            if driver.next_page {
                unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(super::super::MenuCommand::NextPage as usize)), None) };
            }
            if let Some(path) = driver.reopen.take() {
                unsafe { &*driver.state }.preview.borrow_mut().open_file(path).unwrap();
            }
        });
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None) };
    }

    #[test]
    fn audit_dialog_moves_to_the_chosen_list_row() {
        super::super::on_test_desktop("AuditCells", |_| {
            let owner = unsafe { CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Audit test"), WS_OVERLAPPEDWINDOW,
                0, 0, 200, 120, None, None, None, None,
            ) }.unwrap();
            let bounds = PageRect { x: 2.0, y: 3.0, width: 20.0, height: 18.0 };
            let issues = (0..2).map(|row| Issue {
                page_index: 0,
                cell: Cell {
                    owner: TableOwner { anchor: Paragraph { section: 0, index: 0 },
                        ancestors: Vec::new(), control: 0 },
                    model_cell: row as usize, rows: row..row + 1, columns: 0..1, bounds,
                },
                kind: Kind::TextOutside { paragraph: 0, characters: 0..1, bounds },
            }).collect();
            let report = Report { issues, ..Report::default() };
            assert_ne!(unsafe { SetTimer(Some(owner), 1, 10, Some(select_second)) }, 0);
            let result = choose(owner, &report);
            let _ = unsafe { KillTimer(Some(owner), 1) };
            unsafe { DestroyWindow(owner) }.unwrap();
            assert_eq!(result.unwrap(), Some(1));
        });
    }

    unsafe extern "system" fn select_second(owner: HWND, _: u32, _: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        let Ok(list) = (unsafe { GetDlgItem(Some(dialog), LIST) }) else { return };
        unsafe {
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(1)), None);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
        }
    }
}
