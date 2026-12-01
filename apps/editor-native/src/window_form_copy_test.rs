use super::*;
use crate::{
    file_dialog::modal_test::{DOCUMENT_OPEN_REQUEST, FORM_SAVE_REQUEST, VIEW_BACKUP_REQUEST},
    profile_directory::MACRO_TEST_PROFILE,
};
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, workspaces::{WorkspaceChange, WorkspaceCommand}};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, time::{Duration, Instant}};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_OWNER, GetDlgItem, GetDlgItemTextW, GetWindow, IDCANCEL, IDOK, KillTimer, LB_SETCURSEL,
    LBN_SELCHANGE, PostQuitMessage, SendDlgItemMessageW, SendMessageW, SetDlgItemTextW, SetTimer,
};

struct ModalSteps {
    steps: VecDeque<(Vec<u16>, usize)>,
    deadline: Instant,
}

thread_local! {
    static FORM_REPLACEMENT_OVERRIDE: Cell<Option<&'static str>> = const { Cell::new(None) };
    static TWO_LINE_INPUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TABLE_ROWS: std::cell::Cell<u16> = const { std::cell::Cell::new(2) };
    static MACRO_INDEX: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static MACRO_ALIGNMENT_TARGET: Cell<Option<usize>> = const { Cell::new(None) };
    static DRAFT_VALUES: RefCell<Option<Vec<u16>>> = const { RefCell::new(None) };
    static FORM_STORY_KIND: Cell<Option<&'static str>> = const { Cell::new(None) };
    pub(super) static REVIEW_ATTACHMENT_CHOICE: Cell<Option<usize>> = const { Cell::new(None) };
    static REPLACE_EXCHANGE: RefCell<Option<(PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
    static CHANGE_TWO_LINE_RECORD: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static REPLACE_TWO_LINE_SOURCE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static BEFORE_FORM_SELECTION: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static BEFORE_SECTION_RECORD_APPROVAL: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static BEFORE_RECORDING_DELETE: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static CATALOG_DETAILS: RefCell<Option<[String; 3]>> = const { RefCell::new(None) };
    static MASTER_REVIEW: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    static STEPS: RefCell<Option<ModalSteps>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let item = STEPS.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        let (title, command) = state.steps.front()?;
        let popup = unsafe {
            FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())).ok()
                .filter(|popup| GetWindow(*popup, GW_OWNER).ok() == Some(owner))
        };
        if let Some(popup) = popup {
            let command = *command;
            state.steps.pop_front();
            Some((popup, command))
        } else {
            if Instant::now() > state.deadline {
                unsafe { PostQuitMessage(1); }
            }
            None
        }
    });
    if let Some((popup, command)) = item {
        if command == IDOK.0 as usize {
            if let Some((path, bytes)) = REPLACE_EXCHANGE.take() {
                std::fs::write(path, bytes).unwrap();
            }
        }
        unsafe {
            if matches!(command, 617 | 619 | 620 | 621 | 622 | 628 | 629 | 630 | 631 | 632 | 633 | 634 | 635 | 636 | 637 | 638 | 639 | 640 | 641 | 642 | 643 | 644 | 645 | 646 | 648 | 649 | 651 | 652 | 653 | 654 | 656 | 658 | 659 | 660 | 661 | 662 | 663 | 664 | 665 | 666 | 667 | 668 | 669 | 670 | 671 | 672 | 673 | 674..=683 | 685 | 1511 | 1514 | 1518 | 1574 | 1643 | 1690 | 1826 | 1834) {
                let _ = SendDlgItemMessageW(popup, 611, LB_SETCURSEL, WPARAM(MACRO_INDEX.get()), LPARAM(0));
                if let Some(target) = MACRO_ALIGNMENT_TARGET.get() {
                    let selected = SendDlgItemMessageW(popup, 655, 0x014e, WPARAM(target), LPARAM(0));
                    assert_eq!(selected.0, target as isize);
                }
                let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(611 | (LBN_SELCHANGE as usize) << 16)), Some(LPARAM(0)));
                if matches!(command, 617 | 648) {
                    CATALOG_DETAILS.set(Some([612, 613, 614].map(|id| {
                        let mut text = [0; 128];
                        let count = GetDlgItemTextW(popup, id, &mut text) as usize;
                        String::from_utf16_lossy(&text[..count])
                    })));
                }
                if command == 622 && let Some(inject) = BEFORE_FORM_SELECTION.take() { inject(); }
            } else if matches!(command, n if n == IDYES.0 as usize || n == IDNO.0 as usize) && {
                let mut title = [0; 64];
                let len = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(popup, &mut title).max(0) as usize;
                String::from_utf16_lossy(&title[..len]) == "업무 기록 삭제"
            } {
                let default = SendMessageW(popup, windows::Win32::UI::WindowsAndMessaging::DM_GETDEFID, None, None);
                assert_eq!(default.0 as u16, IDNO.0 as u16);
                if command == IDYES.0 as usize && let Some(inject) = BEFORE_RECORDING_DELETE.take() { inject(); }
            } else if command == IDOK.0 as usize && GetDlgItem(Some(popup), 610).is_ok()
                && { let mut title = [0u16; 64]; let len = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(popup, &mut title).max(0) as usize;
                    matches!(String::from_utf16_lossy(&title[..len]).as_str(), "본문 한 줄 입력 기록" | "검토 묶음 메모" | "셀 세로 정렬 선택" | "양식 머리말·꼬리말 선택") }
            {
                if let Some(kind) = FORM_STORY_KIND.take() {
                    let value: Vec<_> = kind.encode_utf16().chain([0]).collect();
                    SetDlgItemTextW(popup, 610, PCWSTR(value.as_ptr())).unwrap();
                } else {
                    DRAFT_VALUES.with_borrow(|value| {
                        if let Some(text) = value {
                            SetDlgItemTextW(popup, 610, PCWSTR(text.as_ptr())).unwrap();
                        }
                    });
                }
            } else if command == IDOK.0 as usize && GetDlgItem(Some(popup), 580).is_ok() {
                let rows: Vec<_> = TABLE_ROWS.get().to_string().encode_utf16().chain([0]).collect();
                SetDlgItemTextW(popup, 580, PCWSTR(rows.as_ptr())).unwrap();
                SetDlgItemTextW(popup, 581, w!("2")).unwrap();
            } else if command == IDOK.0 as usize && GetDlgItem(Some(popup), 564).is_ok() {
                DRAFT_VALUES.with_borrow(|value| {
                    if let Some(value) = value {
                        SetDlgItemTextW(popup, 564, PCWSTR(value.as_ptr())).unwrap();
                    }
                });
            } else if GetDlgItem(Some(popup), 108).is_ok() {
                if let Some(row) = REVIEW_ATTACHMENT_CHOICE.take() {
                    let selected = SendDlgItemMessageW(popup, 110, LB_SETCURSEL, WPARAM(row), LPARAM(0));
                    assert_eq!(selected.0, row as isize);
                }
                if let Some(inject) = BEFORE_SECTION_RECORD_APPROVAL.take() { inject(); }
                let read = |id| {
                    let mut text = [0; 1024];
                    let len = GetDlgItemTextW(popup, id, &mut text) as usize;
                    String::from_utf16_lossy(&text[..len])
                };
                if let Some(path) = CHANGE_TWO_LINE_RECORD.take() {
                    std::fs::write(path, b"{broken").unwrap();
                }
                if let Some(path) = REPLACE_TWO_LINE_SOURCE.take() {
                    let moved = path.with_extension("original");
                    std::fs::rename(&path, &moved).unwrap();
                    std::fs::copy(moved, path).unwrap();
                }
                MASTER_REVIEW.set(Some((read(108), read(109))));
            } else if command == IDOK.0 as usize && GetDlgItem(Some(popup), 610).is_ok() {
                DRAFT_VALUES.with_borrow(|value| {
                    let value = value.as_ref().map_or(w!("#CFE5FA"), |text| PCWSTR(text.as_ptr()));
                    SetDlgItemTextW(popup, 610, value).unwrap();
                });
            } else if command == IDOK.0 as usize && GetDlgItem(Some(popup), 590).is_ok()
                && GetDlgItem(Some(popup), 591).is_ok()
                && GetDlgItem(Some(popup), 592).is_ok() && TWO_LINE_INPUT.get()
            {
                SetDlgItemTextW(popup, 590, w!(" 첫🚀")).unwrap();
                SetDlgItemTextW(popup, 591, w!("둘째")).unwrap();
                SetDlgItemTextW(popup, 592, w!("두 줄 합성 기록")).unwrap();
            } else if GetDlgItem(Some(popup), 592).is_ok() {
                if let Some(replacement) = FORM_REPLACEMENT_OVERRIDE.take() {
                    let value: Vec<_> = replacement.encode_utf16().chain([0]).collect();
                    SetDlgItemTextW(popup, 591, PCWSTR(value.as_ptr())).unwrap();
                }
                DRAFT_VALUES.with_borrow(|value| {
                    let value = value.as_ref().map_or(w!("term=검토 완료"), |text| PCWSTR(text.as_ptr()));
                    SetDlgItemTextW(popup, 592, value).unwrap();
                });
            }
            if command == 1643 {
                click_institution_button(popup);
            } else if command == 681 && crate::macro_library_dialog::TEST_CATALOG_WORK_AREA.get().is_some() {
                click_constrained_catalog_action(popup, command as i32);
            } else {
                let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), Some(LPARAM(0)));
            }
        }
    }
}

fn click_constrained_catalog_action(dialog: HWND, id: i32) {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::ClientToScreen,
        UI::{Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled}, WindowsAndMessaging::{
            BM_CLICK, GetClientRect, GetWindowRect, SB_BOTTOM, SB_TOP, WM_HSCROLL, WM_NEXTDLGCTL, WM_VSCROLL,
        }},
    };
    let bounds = |window| {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(window, &mut rect).unwrap(); }
        rect
    };
    let contains = |outer: RECT, inner: RECT| {
        outer.left <= inner.left && outer.top <= inner.top && inner.right <= outer.right && inner.bottom <= outer.bottom
    };
    let area = crate::macro_library_dialog::TEST_CATALOG_WORK_AREA.get().unwrap();
    let frame = bounds(dialog);
    assert!(contains(area, frame), "macro catalog frame {frame:?} escaped work area {area:?}");
    let mut origin = POINT::default();
    let mut client = RECT::default();
    unsafe {
        GetClientRect(dialog, &mut client).unwrap();
        assert!(ClientToScreen(dialog, &mut origin).as_bool());
    }
    client.left += origin.x;
    client.top += origin.y;
    client.right += origin.x;
    client.bottom += origin.y;
    let list = unsafe { GetDlgItem(Some(dialog), 611) }.unwrap();
    let action = unsafe { GetDlgItem(Some(dialog), id) }.unwrap();
    let alignment = bounds(unsafe { GetDlgItem(Some(dialog), 655) }.unwrap());
    let legacy = bounds(unsafe { GetDlgItem(Some(dialog), 684) }.unwrap());
    assert!(alignment.bottom <= legacy.top, "alignment selector overlaps legacy replay");
    assert!(unsafe { IsWindowEnabled(action) }.as_bool());
    unsafe {
        SendMessageW(dialog, WM_HSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None);
        SendMessageW(dialog, WM_VSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None);
    }
    assert!(contains(client, bounds(list)));
    assert!(!contains(client, bounds(action)), "lower catalog action must begin outside the viewport");
    unsafe { SendMessageW(dialog, WM_NEXTDLGCTL, Some(WPARAM(action.0 as usize)), Some(LPARAM(1))); }
    assert_eq!(unsafe { GetFocus() }, action);
    assert!(contains(client, bounds(action)), "native keyboard focus must reveal the action on both axes");
    unsafe { SendMessageW(dialog, WM_VSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None); }
    assert!(!contains(client, bounds(action)));
    unsafe { SendMessageW(dialog, WM_VSCROLL, Some(WPARAM(SB_BOTTOM.0 as usize)), None); }
    assert!(contains(client, bounds(action)), "scrolling the real HWND must reveal the lower action");
    unsafe { SendMessageW(action, BM_CLICK, None, None); }
}

fn click_institution_button(dialog: HWND) {
    use windows::Win32::{
        Foundation::{RECT, SIZE},
        Graphics::Gdi::{GetDC, GetTextExtentPoint32W, HGDIOBJ, ReleaseDC, SelectObject},
        UI::{Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::{
            BM_CLICK, GetNextDlgTabItem, GetWindowRect, GetWindowTextW, WM_GETFONT, WM_NEXTDLGCTL,
        }},
    };
    unsafe {
        let list = GetDlgItem(Some(dialog), 611).unwrap();
        let replacement = GetDlgItem(Some(dialog), 614).unwrap();
        let status = GetDlgItem(Some(dialog), 615).unwrap();
        let button = GetDlgItem(Some(dialog), 1643).unwrap();
        let mut window = RECT::default();
        let mut list_bounds = RECT::default();
        let mut replacement_bounds = RECT::default();
        let mut status_bounds = RECT::default();
        let mut button_bounds = RECT::default();
        GetWindowRect(dialog, &mut window).unwrap();
        GetWindowRect(list, &mut list_bounds).unwrap();
        GetWindowRect(replacement, &mut replacement_bounds).unwrap();
        GetWindowRect(status, &mut status_bounds).unwrap();
        GetWindowRect(button, &mut button_bounds).unwrap();
        assert!(window.left < button_bounds.left && button_bounds.right < window.right);
        assert!(window.top < button_bounds.top && button_bounds.bottom < window.bottom);
        assert!(list_bounds.bottom < button_bounds.top && button_bounds.right <= list_bounds.right);
        assert!(button_bounds.right < replacement_bounds.left && button_bounds.bottom < status_bounds.top);

        let mut caption = [0; 64];
        let len = GetWindowTextW(button, &mut caption) as usize;
        assert_eq!(String::from_utf16_lossy(&caption[..len]), "바탕쪽 기관 값으로 실행");
        let dc = GetDC(Some(button));
        let font = SendMessageW(button, WM_GETFONT, None, None);
        assert_ne!(font.0, 0);
        let previous = SelectObject(dc, HGDIOBJ(font.0 as _));
        let mut extent = SIZE::default();
        let measured = GetTextExtentPoint32W(dc, &caption[..len], &mut extent);
        SelectObject(dc, previous);
        ReleaseDC(Some(button), dc);
        assert!(measured.as_bool());
        assert!(extent.cx + 12 <= button_bounds.right - button_bounds.left);

        assert_eq!(GetNextDlgTabItem(dialog, Some(list), false).unwrap(), button);
        SendMessageW(dialog, WM_NEXTDLGCTL, Some(WPARAM(list.0 as usize)), Some(LPARAM(1)));
        SendMessageW(dialog, WM_NEXTDLGCTL, None, None);
        assert_eq!(GetFocus(), button);
        SendMessageW(button, BM_CLICK, None, None);
    }
}

fn run_menu(window: &Window, approval: Option<bool>, output: Option<(PathBuf, bool)>) {
    run_draft_menu(window, 622, approval, output);
}

fn run_draft_menu(window: &Window, button: usize, approval: Option<bool>, output: Option<(PathBuf, bool)>) {
    let mut steps = VecDeque::from([("저장된 반복 치환", button)]);
    if let Some(approved) = approval {
        steps.push_back((if button == 622 { "본문 반복 치환" } else { "기본 초안 변수" }, IDOK.0 as usize));
        steps.push_back(("업무 양식 사본 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
    }
    run_macro_steps(window, steps, output, approval == Some(true));
}

pub(super) fn set_macro_test_index(index: usize) { MACRO_INDEX.set(index); }

pub(super) fn set_macro_test_input(value: Option<&str>) {
    DRAFT_VALUES.set(value.map(|value| value.encode_utf16().chain([0]).collect()));
}

pub(super) fn before_macro_review_response(action: impl FnOnce() + 'static) {
    BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(action)));
}

pub(super) fn run_macro_steps(window: &Window, steps: VecDeque<(&str, usize)>, output: Option<(PathBuf, bool)>, pick_expected: bool) {
    drive_macro_steps(window, steps, output, pick_expected, || unsafe {
        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::MacroLibrary as usize)), Some(LPARAM(0)));
    });
}

pub(super) fn drive_macro_steps<T>(
    window: &Window, steps: VecDeque<(&str, usize)>, output: Option<(PathBuf, bool)>,
    pick_expected: bool, invoke: impl FnOnce() -> T,
) -> T {
    STEPS.set(Some(ModalSteps {
        steps: steps.into_iter().map(|(title, command)| (title.encode_utf16().chain([0]).collect(), command)).collect(),
        deadline: Instant::now() + Duration::from_secs(10),
    }));
    FORM_SAVE_REQUEST.set(output);
    let timer = unsafe { SetTimer(Some(window.hwnd), 1, 20, Some(drive)) };
    assert_ne!(timer, 0);
    let result = invoke();
    unsafe { let _ = KillTimer(Some(window.hwnd), timer); }
    let remaining: Vec<_> = STEPS.take().unwrap().steps.into_iter()
        .map(|(title, _)| String::from_utf16_lossy(&title[..title.len() - 1]))
        .collect();
    assert!(remaining.is_empty(), "unconsumed macro dialogs {remaining:?}, editor notice {:?}",
        window.state.preview.borrow().notice());
    assert_eq!(FORM_SAVE_REQUEST.take().is_none(), pick_expected, "save dialog invocation");
    result
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_cell_vertical_alignment_recording_menu_round_trip() {
    use crate::file_dialog::VIEW_BACKUP_REQUEST;
    use jueony_editor_native::{CellParagraph, CellTextRange, CellVerticalAlignment, PageLength, ReplaceCellText, TextPosition};
    use std::os::windows::fs::OpenOptionsExt;
    use super::window_tabs_test::click_table_cell;

    on_test_desktop("VerticalCellMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
        let store = MacroStore::open(&macro_path).unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE); }
        let revision = || state.preview.borrow().document_version();
        let undo = || unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
        set_macro_test_index(0);

        for (format, ext, preferred) in [
            (DocumentFormat::Hwp, "hwp", CellVerticalAlignment::Bottom),
            (DocumentFormat::Hwpx, "hwpx", CellVerticalAlignment::Center),
        ] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("세로 정렬 {ext}") },
            ).unwrap() else { panic!("workspace") };
            let name = "셀 세로 정렬";
            store.save(workspace, name, "전", "후").unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let seeded = editor.insert_table_with_width(blank, TextPosition { paragraph, byte: 0 }, 2, 2, PageLength(24000)).unwrap();
            let cell = CellParagraph { table: seeded.table, row: 0, column: 0, paragraph: 0 };
            let neighbor = CellParagraph { column: 1, ..cell };
            let (width, _) = editor.table_cell_size(seeded.version, cell).unwrap();
            let mut version = editor.set_table_cell_size(seeded.version, cell, (width, PageLength(5000))).unwrap();
            for (paragraph, replacement) in [(cell, "세로 정렬 한🙂"), (neighbor, "이웃")] {
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let source = scratch.path().join(format!("vertical-source.{ext}"));
            let replay = scratch.path().join(format!("vertical-replay.{ext}"));
            let original = editor.encode_document(version, format).unwrap();
            std::fs::write(&source, &original).unwrap();
            std::fs::write(&replay, &original).unwrap();
            let read = editor.open_document(&original).unwrap();
            let before = editor.cell_vertical_alignment(read, cell).unwrap();
            let changed = if before == preferred { CellVerticalAlignment::Top } else { preferred };
            let label = match changed {
                CellVerticalAlignment::Top => "위",
                CellVerticalAlignment::Center => "가운데",
                CellVerticalAlignment::Bottom => "아래",
            };
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            click_table_cell(&window, 0, 0, false);
            let initial = revision();
            assert_eq!(state.preview.borrow().current_table_row_break_macro(), Ok((initial, cell)));
            let record = |answer| {
                set_macro_test_input(Some(label));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 681), ("셀 세로 정렬 선택", IDOK.0 as usize),
                    ("셀 세로 정렬 기록 확인", answer),
                ]), None, true);
                set_macro_test_input(None);
            };
            use windows::Win32::Foundation::RECT;
            let constrained = (format == DocumentFormat::Hwp).then_some(RECT { left: 64, top: 64, right: 484, bottom: 514 });
            let previous_area = crate::macro_library_dialog::TEST_CATALOG_WORK_AREA.replace(constrained);
            record(IDCANCEL.0 as usize);
            crate::macro_library_dialog::TEST_CATALOG_WORK_AREA.set(previous_area);
            assert_eq!(revision(), initial);
            assert!(store.load_recording(workspace, name).unwrap().is_none());

            let lock = macro_path.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let held = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(lock).unwrap();
            record(IDOK.0 as usize);
            drop(held);
            assert_eq!(revision(), initial);
            assert!(store.load_recording(workspace, name).unwrap().is_none());
            record(IDOK.0 as usize);
            assert_eq!(revision().revision, initial.revision + 1);
            let recorded = macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let recorded = std::fs::read(recorded).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&recorded).unwrap()["schema"], 36);

            let stored = store.load_recording(workspace, name).unwrap().unwrap();
            let exchange = scratch.path().join(format!("vertical-{ext}.json"));
            VIEW_BACKUP_REQUEST.set(Some((exchange.clone(), false)));
            run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 656)]), None, true);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
            let transfer = MacroStore::preview_manual_import(&exchange, workspace).unwrap();
            assert_eq!(transfer.label(), format!("표 셀 세로 정렬 · {label}"));
            let definition = store.list(workspace).unwrap().pop().unwrap();
            store.remove_reviewed_recording(store.review_recording_removal(&definition).unwrap().unwrap()).unwrap();
            assert!(store.load_recording(workspace, name).unwrap().is_none());

            for answer in [IDCANCEL, IDOK] {
                VIEW_BACKUP_REQUEST.set(Some((exchange.clone(), false)));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 657),
                    ("반복 작업 기록 가져오기 확인", answer.0 as usize),
                ]), None, true);
                assert!(VIEW_BACKUP_REQUEST.take().is_none());
                let imported = store.load_recording(workspace, name).unwrap();
                assert_eq!(imported.as_ref(), (answer == IDOK).then_some(&stored));
                assert_eq!(revision().revision, initial.revision + 1);
            }
            undo();
            let undone = revision();
            undo();
            assert_eq!(revision(), undone);

            assert!(state.create_document_tab(hwnd, Some(replay.clone())));
            click_table_cell(&window, 0, 1, false);
            let initial = revision();
            assert_eq!(state.preview.borrow().current_table_row_break_macro(), Ok((initial, neighbor)));
            run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 681)]), None, true);
            assert_eq!(revision(), initial);
            click_table_cell(&window, 0, 0, false);
            assert_eq!(state.preview.borrow().current_table_row_break_macro(), Ok((initial, cell)));
            for answer in [IDCANCEL, IDOK] {
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 681), ("셀 세로 정렬 기록 확인", answer.0 as usize),
                ]), None, true);
                assert_eq!(revision().revision, initial.revision + u64::from(answer == IDOK));
            }
            let output = scratch.path().join(format!("vertical-output.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.cell_vertical_alignment(reopened, cell), Ok(changed));
            assert_eq!(editor.cell_vertical_alignment(reopened, neighbor), editor.cell_vertical_alignment(read, neighbor));
            assert_eq!(editor.cell_alignment(reopened, cell), editor.cell_alignment(read, cell));
            assert_eq!(editor.table_cell_size(reopened, cell), editor.table_cell_size(read, cell));
            assert_eq!(editor.cell_paragraph(reopened, cell), Ok("세로 정렬 한🙂"));
            assert_eq!(editor.cell_paragraph(reopened, neighbor), Ok("이웃"));
            assert_eq!(std::fs::read(source).unwrap(), original);
            assert_eq!(std::fs::read(replay).unwrap(), original);
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_macro_catalog_same_name_preserves_action_and_recipe() {
    use jueony_editor_native::macro_store::final_two_line::{
        FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording,
    };

    on_test_desktop("SameNameMacroCatalog", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(scratch.path()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
        else { panic!("workspace creation") };
        let store = MacroStore::open(scratch.path()).unwrap();
        let name = "동일 이름";
        store.save(workspace, name, "정의 원문", "정의 치환").unwrap();
        let recording = FinalTwoLineRecording {
            format: FinalTwoLineFormat::Hwpx, source: "기록 원문".into(),
            lines: ["첫 줄".into(), "둘째 줄".into()], local_style: "본문".into(), english_style: String::new(),
            direction: FinalTwoLineDirection::Default, resolved_format: Some([1; 32]),
        };
        store.save_final_two_line_recording(workspace, name, &recording).unwrap();
        let definitions = store.list(workspace).unwrap();
        let recordings = store.list_final_two_line_recordings(workspace).unwrap();
        let window = Window::create().unwrap();
        for (row, command, action, before, after) in [
            (0, 617, MacroLibraryAction::Run(0), "정의 원문", "정의 치환"),
            (1, 648, MacroLibraryAction::RunFinalTwoLine(0), "기록 원문", "첫 줄\r\n둘째 줄"),
        ] {
            MACRO_INDEX.set(row);
            let selected = drive_macro_steps(&window, VecDeque::from([("저장된 반복 치환", command)]), None, true,
                || show_macro_library(window.hwnd, "합성 업무", &definitions, &recordings)).unwrap();
            assert_eq!(selected, Some(action));
            if let Some(MacroLibraryAction::RunFinalTwoLine(index)) = selected {
                assert_eq!(recordings[index].1, recording);
            }
            assert_eq!(CATALOG_DETAILS.take().unwrap(), [name, before, after].map(str::to_owned));
        }
        MACRO_INDEX.set(0);
        MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_business_form_menu_saves_only_approved_new_paths() {
    const FORM_ID: &str = "SYN-N040-001 / v1 / 시험용 합성 양식";
    const UNFILLED: &str = "시험용 합성 양식 SYN-N040-001 v1 / 붙임 1: PLACEHOLDER";
    const FILLED: &str = "시험용 합성 양식 SYN-N040-001 v1 / 붙임 1: 검토 완료";
    const REPLACEMENT: &str = "시험용 합성 양식 SYN-N040-001 v1 / 붙임 1: ${term}";
    const OTHER_ENCLOSURE: &str = "붙임 2: PLACEHOLDER";
    const REOPEN: &str = "JUEONY_NR23_REOPEN_COPY";
    if std::env::var_os(REOPEN).is_some() {
        on_test_desktop("BusinessFormReopen", |_| {
            let window = Window::create().unwrap();
            let path = PathBuf::from(std::env::var_os(REOPEN).unwrap());
            let profile = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(profile.path().to_owned()));
            window.state.open_document_path(window.hwnd, path.clone());
            let view = window.state.preview.borrow();
            assert_eq!(view.file_path(), Some(path.as_path()));
            assert_eq!(view.paragraph_snapshot().unwrap().text, FILLED);
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_file(path).unwrap();
            assert_eq!(reader.paragraph(reopened, Paragraph { section: 0, index: 1 }), Ok(OTHER_ENCLOSURE));
        });
        return;
    }
    on_test_desktop("BusinessFormCopy", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspaces).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무" }
        ).unwrap() else { panic!("workspace creation") };
        MacroStore::open(&macros).unwrap().save(workspace, FORM_ID, UNFILLED, REPLACEMENT).unwrap();

        let definitions = MacroStore::open(&macros).unwrap().list(workspace).unwrap();
        assert_eq!(definitions[0].name(), FORM_ID);
        assert_eq!(definitions[0].needle_template(), UNFILLED);
        assert_eq!(definitions[0].replacement_template(), REPLACEMENT);
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        run_menu(&window, None, Some((scratch.path().join("unexpected.hwp"), true)));
        assert!(!scratch.path().join("unexpected.hwp").exists());
        assert_eq!(window.state.preview.borrow().notice(), Some("양식 원본을 먼저 파일로 저장하세요."));

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let template = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: UNFILLED,
            }).unwrap();
            let split = editor.split_paragraph(template, jueony_editor_native::TextPosition {
                paragraph, byte: UNFILLED.len(),
            }).unwrap();
            let second = split.caret.paragraph;
            let template = editor.replace_text(ReplaceText {
                version: split.version, range: TextRange { paragraph: second, bytes: 0..0 },
                replacement: OTHER_ENCLOSURE,
            }).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            editor.save_new_file(template, source.clone()).unwrap();
            let baseline = Sha256::digest(std::fs::read(&source).unwrap());
            let target = scratch.path().join(format!("output.{ext}"));
            let occupied = scratch.path().join(format!("occupied.{ext}"));
            std::fs::write(&occupied, b"existing target").unwrap();

            let wrong_source = scratch.path().join(format!("wrong-version.{ext}"));
            let wrong_text = UNFILLED.replace("v1", "v2");
            let version = editor.replace_text(ReplaceText {
                version: template, range: TextRange { paragraph, bytes: 0..UNFILLED.len() }, replacement: &wrong_text,
            }).unwrap();
            editor.save_new_file(version, wrong_source.clone()).unwrap();
            let wrong_baseline = std::fs::read(&wrong_source).unwrap();
            window.state.open_document_path(window.hwnd, wrong_source.clone());
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 622),
                ("본문 반복 치환", IDOK.0 as usize),
            ]), Some((target.clone(), false)), false);
            assert_eq!(window.state.preview.borrow().notice(), Some("원본에 찾을 문구가 없습니다."));
            assert_eq!(std::fs::read(&wrong_source).unwrap(), wrong_baseline);
            assert!(!target.exists());
            window.state.open_document_path(window.hwnd, source.clone());
            let original_version = window.state.preview.borrow().paragraph_snapshot().unwrap().version;
            let hwnd = window.hwnd;
            let other_path = wrong_source.clone();
            let switch_source = move || {
                let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
                assert!(state.create_document_tab(hwnd, Some(other_path)));
            };
            BEFORE_FORM_SELECTION.set(Some(Box::new(switch_source.clone())));
            run_menu(&window, None, Some((target.clone(), false)));
            assert_eq!(window.state.preview.borrow().notice(), Some("양식 원본 탭이나 문서가 변경되었습니다. 다시 선택하세요."));
            assert!(!target.exists());
            window.state.close_active_tab(window.hwnd);

            let reviewed_steps = VecDeque::from([
                ("저장된 반복 치환", 622),
                ("본문 반복 치환", IDOK.0 as usize),
                ("업무 양식 사본 확인", IDOK.0 as usize),
            ]);
            before_macro_review_response(switch_source);
            run_macro_steps(&window, reviewed_steps.clone(), Some((target.clone(), false)), false);
            assert_eq!(window.state.preview.borrow().notice(), Some("양식 원본 탭이나 문서가 변경되었습니다. 다시 선택하세요."));
            assert!(!target.exists());
            window.state.close_active_tab(window.hwnd);

            let late_source = source.clone();
            before_macro_review_response(move || {
                let old = late_source.with_extension("moved");
                std::fs::rename(&late_source, &old).unwrap();
                std::fs::copy(old, late_source).unwrap();
            });
            run_macro_steps(&window, reviewed_steps.clone(), Some((target.clone(), false)), false);
            assert_eq!(window.state.preview.borrow().notice(), Some("양식 원본이 변경되었습니다. 다시 여세요."));
            assert!(!target.exists());
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("moved"), &source).unwrap();

            let late_workspace = workspaces.clone();
            before_macro_review_response(move || {
                let mut store = WorkspaceStore::open(&late_workspace).unwrap();
                store.apply(WorkspaceCommand::CreateWorkspace { name: if ext == "hwp" { "검토 중 선택한 합성 업무 A" } else { "검토 중 선택한 합성 업무 B" } }).unwrap();
            });
            run_macro_steps(&window, reviewed_steps, Some((target.clone(), false)), false);
            assert_eq!(window.state.preview.borrow().notice(),
                Some("작업하는 동안 업무가 바뀌었습니다. 반복 치환 정의를 다시 선택하세요."));
            assert!(!target.exists());
            store = WorkspaceStore::open(&workspaces).unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

            DRAFT_VALUES.set(Some(vec![0]));
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 622),
                ("본문 반복 치환", IDOK.0 as usize),
                ("본문 반복 치환", IDCANCEL.0 as usize),
            ]), Some((target.clone(), false)), false);
            DRAFT_VALUES.set(None);
            assert!(!target.exists());
            run_menu(&window, Some(true), Some((source.clone(), false)));
            assert_eq!(Sha256::digest(std::fs::read(&source).unwrap()), baseline);
            assert_eq!(window.state.preview.borrow().file_path(), Some(source.as_path()));

            MASTER_REVIEW.take();
            run_menu(&window, Some(false), Some((target.clone(), true)));
            let (before, after) = MASTER_REVIEW.take().expect("양식 사본 검토 내용을 읽어야 합니다");
            assert!(before.contains(FORM_ID));
            assert!(before.contains(&source.display().to_string()));
            assert!(before.ends_with(UNFILLED));
            assert_eq!(after, FILLED);
            assert!(!target.exists());
            run_menu(&window, Some(true), Some((target.clone(), true)));
            assert!(!target.exists());
            run_menu(&window, Some(true), Some((occupied.clone(), false)));
            assert_eq!(window.state.preview.borrow().notice(), Some("같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요."));
            assert_eq!(std::fs::read(occupied).unwrap(), b"existing target");
            assert!(!target.exists());

            let held = std::rc::Rc::new(RefCell::new(None));
            let capture = held.clone();
            let workspace_path = workspaces.clone();
            before_macro_review_response(move || {
                let mut other_window = WorkspaceStore::open(&workspace_path).unwrap();
                let revision = other_window.state().revision();
                let guard = other_window.guard_workspace_activation(workspace.get(), revision).unwrap();
                assert!(capture.replace(Some(guard)).is_none());
            });
            run_menu(&window, Some(true), Some((target.clone(), false)));
            assert!(held.borrow().is_some());
            assert_eq!(window.state.preview.borrow().notice(), Some("다른 창에서 업무를 저장하고 있습니다."));
            assert!(!target.exists());
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().version, original_version);
            assert_eq!(Sha256::digest(std::fs::read(&source).unwrap()), baseline);
            drop(held.borrow_mut().take());

            let readback_checked = std::rc::Rc::new(Cell::new(false));
            let checked = readback_checked.clone();
            let guarded_source = source.clone();
            let published_target = target.clone();
            jueony_editor_native::observe_next_save_readback(move |path| {
                assert_eq!(path, published_target.as_path());
                assert!(std::fs::OpenOptions::new().write(true).open(&guarded_source).is_err());
                assert!(std::fs::rename(&guarded_source, guarded_source.with_extension("racing")).is_err());
                checked.set(true);
            });
            run_menu(&window, Some(true), Some((target.clone(), false)));
            assert!(readback_checked.get());
            assert!(std::fs::OpenOptions::new().write(true).open(&source).is_ok());
            assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
            window.state.close_active_tab(window.hwnd);
            let again = scratch.path().join(format!("repeat.{ext}"));
            run_menu(&window, Some(true), Some((again.clone(), false)));
            assert_eq!(window.state.preview.borrow().file_path(), Some(again.as_path()));
            window.state.close_active_tab(window.hwnd);
            if format == DocumentFormat::Hwpx {
                let result = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths", "--ignored"])
                    .env(REOPEN, &again)
                    .status().unwrap();
                assert!(result.success());
            }
            let saved = editor.open_file(target).unwrap();
            assert!(editor.encode_document(saved, format).is_ok());
            assert_eq!(editor.paragraph(saved, paragraph).unwrap(), FILLED);
            assert_eq!(editor.paragraph(saved, second).unwrap(), OTHER_ENCLOSURE);
            let repeated = editor.open_file(again).unwrap();
            assert_eq!(editor.paragraph(repeated, paragraph).unwrap(), FILLED);
            assert_eq!(editor.paragraph(repeated, second).unwrap(), OTHER_ENCLOSURE);
            unsafe {
                SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), Some(LPARAM(0)));
            }
            let view = window.state.preview.borrow();
            assert_eq!(view.file_path(), Some(source.as_path()));
            assert_eq!(view.paragraph_snapshot().unwrap().version, original_version);
            assert_eq!(view.paragraph_snapshot().unwrap().text, UNFILLED);
            assert_eq!(Sha256::digest(std::fs::read(&source).unwrap()), baseline);
            drop(view);

            let offline_source = scratch.path().join(format!("unopened-template.{ext}"));
            let offline_output = scratch.path().join(format!("offline-copy.{ext}"));
            std::fs::copy(&source, &offline_source).unwrap();
            let source_tab = window.state.active_document_tab();
            assert!(window.state.create_document_tab(window.hwnd, None));
            let dirty_tab = window.state.active_document_tab().unwrap();
            assert!(window.state.preview.borrow_mut().insert_character('별'));
            let (dirty_version, dirty_text) = {
                let preview = window.state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                (snapshot.version, snapshot.text.to_owned())
            };
            let assert_dirty_tab = || {
                assert_eq!(window.state.active_document_tab(), Some(dirty_tab));
                let preview = window.state.preview.borrow();
                assert!(preview.has_unsaved_changes());
                assert!(preview.file_path().is_none());
                let snapshot = preview.paragraph_snapshot().unwrap();
                assert_eq!(snapshot.version, dirty_version);
                assert_eq!(snapshot.text, dirty_text);
            };
            let run_from_file = |approve, pick_expected| {
                DOCUMENT_OPEN_REQUEST.set(Some(offline_source.clone()));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 680), ("본문 반복 치환", IDOK.0 as usize),
                    ("업무 양식 사본 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize),
                ]), Some((offline_output.clone(), false)), pick_expected);
                assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
            };
            run_from_file(false, false);
            assert_dirty_tab();
            assert!(!offline_output.exists());
            let (before, after) = MASTER_REVIEW.take().expect("파일에서 고른 원본의 검토 내용을 읽어야 합니다");
            assert!(before.contains(&offline_source.display().to_string()));
            assert!(before.ends_with(UNFILLED));
            assert_eq!(after, FILLED);

            let replaced = offline_source.clone();
            before_macro_review_response(move || {
                let original = replaced.with_extension("selected-original");
                std::fs::rename(&replaced, &original).unwrap();
                std::fs::copy(original, replaced).unwrap();
            });
            run_from_file(true, false);
            assert_dirty_tab();
            assert_eq!(window.state.preview.borrow().notice(), Some("양식 원본이 변경되었습니다. 다시 여세요."));
            assert!(!offline_output.exists());
            std::fs::remove_file(&offline_source).unwrap();
            std::fs::rename(offline_source.with_extension("selected-original"), &offline_source).unwrap();

            run_from_file(true, true);
            assert_ne!(window.state.active_document_tab(), Some(dirty_tab));
            assert_eq!(window.state.preview.borrow().file_path(), Some(offline_output.as_path()));
            let reopened = editor.open_file(offline_output).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph).unwrap(), FILLED);
            assert_eq!(editor.paragraph(reopened, second).unwrap(), OTHER_ENCLOSURE);
            assert_eq!(Sha256::digest(std::fs::read(offline_source).unwrap()), baseline);
            window.state.close_active_tab(window.hwnd);
            assert_dirty_tab();
            let discarded = scratch.path().join(format!("discarded-tab.{ext}"));
            drive_macro_steps(&window, VecDeque::from([("Jueony", IDNO.0 as usize)]),
                Some((discarded.clone(), false)), false, || window.state.close_active_tab(window.hwnd));
            assert_eq!(window.state.active_document_tab(), source_tab);
            assert!(!discarded.exists());

            use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, ReplaceHeaderFooterText};
            let WorkspaceChange::WorkspaceCreated(story_workspace) = store.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("양식 쪽 영역 {ext}") },
            ).unwrap() else { panic!("workspace") };
            MacroStore::open(&macros).unwrap().save(story_workspace, "쪽 영역 양식", "상태표식", "${term}").unwrap();
            let (kind, sibling_kind, story_label) = if format == DocumentFormat::Hwp {
                (HeaderFooterKind::Header, HeaderFooterKind::Footer, "머리말")
            } else {
                (HeaderFooterKind::Footer, HeaderFooterKind::Header, "꼬리말")
            };
            let original = editor.open_file(source.clone()).unwrap();
            let original = editor.replace_text(ReplaceText {
                version: original, range: TextRange { paragraph, bytes: 0..UNFILLED.len() }, replacement: "본문 상태표식",
            }).unwrap();
            let story = editor.create_header_footer(original, 0, kind, HeaderFooterPages::All).unwrap();
            let sibling = editor.create_header_footer(story.version, 0, sibling_kind, HeaderFooterPages::All).unwrap();
            let original = editor.replace_header_footer_text(ReplaceHeaderFooterText {
                version: sibling.version, address: story.address, bytes: 0..0, replacement: "소속 상태표식",
            }).unwrap();
            let original = editor.replace_header_footer_text(ReplaceHeaderFooterText {
                version: original, address: sibling.address, bytes: 0..0, replacement: "별도 상태표식",
            }).unwrap();
            let original = editor.bold_header_footer(original, story.address).unwrap();
            let story_source = scratch.path().join(format!("story-source.{ext}"));
            let story_output = scratch.path().join(format!("story-output.{ext}"));
            editor.save_new_file(original, story_source.clone()).unwrap();
            let original_bytes = std::fs::read(&story_source).unwrap();
            window.state.open_document_path(window.hwnd, story_source.clone());
            let story_version = window.state.preview.borrow().document_version();
            let run_story = |approve| {
                FORM_STORY_KIND.set(Some(story_label));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 682), ("양식 머리말·꼬리말 선택", IDOK.0 as usize),
                    ("본문 반복 치환", IDOK.0 as usize),
                    ("업무 양식 사본 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize),
                ]), Some((story_output.clone(), false)), approve);
                assert!(FORM_STORY_KIND.take().is_none());
            };
            run_story(false);
            assert!(!story_output.exists());
            assert_eq!(window.state.preview.borrow().document_version(), story_version);
            let (before, after) = MASTER_REVIEW.take().unwrap();
            assert!(before.contains(story_label) && before.ends_with("소속 상태표식"));
            assert!(after.ends_with("소속 검토 완료"));
            run_story(true);
            assert_eq!(window.state.preview.borrow().file_path(), Some(story_output.as_path()));
            let saved = editor.open_file(story_output).unwrap();
            assert_eq!(editor.header_footer_text(saved, story.address), Ok("소속 검토 완료"));
            assert_eq!(editor.header_footer_text(saved, sibling.address), Ok("별도 상태표식"));
            assert_eq!(editor.header_footer_bold(saved, story.address), Ok(true));
            assert_eq!(editor.paragraph(saved, paragraph), Ok("본문 상태표식"));
            assert_eq!(std::fs::read(story_source).unwrap(), original_bytes);
            window.state.close_active_tab(window.hwnd);
            window.state.close_active_tab(window.hwnd);
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        }
        let WorkspaceChange::WorkspaceCreated(other) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "별도 업무" }
        ).unwrap() else { panic!("workspace creation") };
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(MacroStore::open(&macros).unwrap().list(other).unwrap().is_empty());
        assert_eq!(MacroStore::open(&macros).unwrap().list(workspace).unwrap().len(), 1);
        if let Some(fixtures) = std::env::var_os("JUEONY_G099_TWO_PARAGRAPH_FIXTURES") {
            exercise_two_paragraph_form_copy(&window, &mut store, &macros, scratch.path(), Path::new(&fixtures));
        }
        if let Some(fixtures) = std::env::var_os("JUEONY_N040_THREE_PARAGRAPH_FIXTURES") {
            exercise_deep_form_copy(&window, &mut store, &macros, scratch.path(), Path::new(&fixtures), 3);
        }
        if let Some(fixtures) = std::env::var_os("JUEONY_N040_FOUR_PARAGRAPH_FIXTURES") {
            exercise_deep_form_copy(&window, &mut store, &macros, scratch.path(), Path::new(&fixtures), 4);
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

fn exercise_two_paragraph_form_copy(
    window: &Window, workspaces: &mut WorkspaceStore, macros: &Path, output_dir: &Path, fixtures: &Path,
) {
    use jueony_editor_native::HeaderFooterKind::{Footer, Header};
    use jueony_editor_native::HeaderFooterPages;

    let ok = IDOK.0 as usize;
    for (extension, kind, sibling_kind, label, needle, expected, changed_line) in [
        ("hwp", Header, Footer, "머리말", "🙂", "가검토 완료다\r\n라😀끝", 0),
        ("hwpx", Footer, Header, "꼬리말", "😀", "가🙂다\r\n라검토 완료끝", 1),
    ] {
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: &format!("두 문단 양식 {extension}") },
        ).unwrap() else { panic!("workspace creation") };
        MacroStore::open(macros).unwrap().save(workspace, "직접 두 문단 양식", needle, "${term}").unwrap();
        let source = output_dir.join(format!("two-paragraph-form.{extension}"));
        let target = output_dir.join(format!("two-paragraph-copy.{extension}"));
        let original_bytes = std::fs::read(fixtures.join(format!("direct-two-stories.{extension}"))).unwrap();
        std::fs::write(&source, &original_bytes).unwrap();
        let mut editor = jueony_editor_native::open();
        let original = editor.open_file(source.clone()).unwrap();
        let address = editor.direct_page_header_footer(original, 0, kind).unwrap().unwrap();
        let sibling = editor.direct_page_header_footer(original, 0, sibling_kind).unwrap().unwrap();
        assert_eq!(address.pages, HeaderFooterPages::All);
        let projection = |reader: &jueony_editor_native::Jueony, version, owner| {
            reader.two_paragraph_header_footer(version, 0, owner).unwrap()
        };
        let before = projection(&editor, original, address);
        let other = projection(&editor, original, sibling);
        assert_eq!(before.0, "가🙂다\r\n라😀끝");
        assert_ne!(before.1[0], before.1[1]);
        window.state.open_document_path(window.hwnd, source.clone());
        let current = window.state.preview.borrow().document_version();
        let run = |answer: Option<usize>, pick_save| {
            FORM_STORY_KIND.set(Some(label));
            let mut steps = VecDeque::from([
                ("저장된 반복 치환", 682), ("양식 머리말·꼬리말 선택", ok), ("본문 반복 치환", ok),
            ]);
            if let Some(answer) = answer { steps.push_back(("업무 양식 사본 확인", answer)); }
            run_macro_steps(window, steps, Some((target.clone(), false)), pick_save);
            assert!(FORM_STORY_KIND.take().is_none());
        };

        set_macro_test_input(Some(&format!("term={}", "가".repeat(145))));
        run(None, false);
        set_macro_test_input(None);
        assert!(!target.exists());
        assert_eq!(window.state.preview.borrow().document_version(), current);
        assert_eq!(window.state.preview.borrow().notice(),
            Some("현재 쪽에 직접 지정된 머리말·꼬리말에서 문구와 표시 범위(최대 네 문단)를 확인하세요."));

        run(Some(IDCANCEL.0 as usize), false);
        let (review_before, review_after) = MASTER_REVIEW.take().unwrap();
        assert!(review_before.contains(label) && review_before.ends_with(&before.0));
        assert!(review_after.ends_with(expected));
        assert!(!target.exists());
        assert_eq!(window.state.preview.borrow().document_version(), current);

        run(Some(ok), true);
        assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
        let saved = editor.open_file(target).unwrap();
        assert_eq!(editor.direct_page_header_footer(saved, 0, kind), Ok(Some(address)));
        let after = projection(&editor, saved, address);
        assert_eq!(after.0, expected);
        assert_eq!(after.1[1 - changed_line], before.1[1 - changed_line]);
        assert_eq!(projection(&editor, saved, sibling), other);
        assert_eq!(editor.paragraph(saved, Paragraph { section: 0, index: 0 }), Ok("본문 표시 위치"));
        assert_eq!(std::fs::read(source).unwrap(), original_bytes);
        window.state.close_active_tab(window.hwnd);
        window.state.close_active_tab(window.hwnd);
    }
}

fn exercise_deep_form_copy(
    window: &Window, workspaces: &mut WorkspaceStore, macros: &Path, output_dir: &Path, fixtures: &Path, count: usize,
) {
    use jueony_editor_native::{HeaderFooterKind::{Footer, Header}, HeaderFooterPages};

    let (kind, sibling_kind, story_label, needle) = if count == 3 {
        (Header, Footer, "머리말", "세 번째 머리말")
    } else {
        (Footer, Header, "꼬리말", "({{본문:안내}})")
    };
    let ok = IDOK.0 as usize;
    for extension in ["hwp", "hwpx"] {
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: &format!("{count}문단 양식 {extension}") },
        ).unwrap() else { panic!("workspace creation") };
        let store = MacroStore::open(macros).unwrap();
        store.save(workspace, "변경할 정의", needle, "${term}").unwrap();
        if count == 3 {
            store.save(workspace, "중복 확인", "({{부서}})", "${term}").unwrap();
        }
        let fixture = if count == 3 { format!("기관-혼합.{extension}") } else { format!("four-paragraph-{extension}.{extension}") };
        let source = output_dir.join(format!("form-{count}.{extension}"));
        let target = output_dir.join(format!("completed-form-{count}.{extension}"));
        let source_bytes = std::fs::read(fixtures.join(fixture)).unwrap();
        std::fs::write(&source, &source_bytes).unwrap();
        let mut editor = jueony_editor_native::open();
        let original = editor.open_file(source.clone()).unwrap();
        let owner = editor.direct_page_header_footer(original, 0, kind).unwrap().unwrap();
        assert_eq!(owner.pages, if count == 3 { HeaderFooterPages::All } else { HeaderFooterPages::Odd });
        let (before, before_styles) = editor.header_footer_form(original, 0, owner)
            .unwrap_or_else(|| panic!("expected visible authored form: {count} paragraphs in {extension}"));
        assert_eq!(before_styles.len(), count);
        assert!(before.split("\r\n").last().unwrap().contains(needle));
        let sibling = editor.direct_page_header_footer(original, 0, sibling_kind).unwrap().unwrap();
        let sibling_before = editor.header_footer_form(original, 0, sibling).unwrap();
        let even_footer = |editor: &jueony_editor_native::Jueony, version, section| {
            editor.header_footers(version, section).unwrap().into_iter()
                .find(|address| address.kind == Footer && address.pages == HeaderFooterPages::Even)
        };
        let even = even_footer(&editor, original, owner.anchor.section).unwrap();
        let even_before = editor.header_footer_text(original, even).unwrap().to_owned();
        let body = Paragraph { section: 0, index: 0 };
        let body_before = editor.paragraph(original, body).unwrap().to_owned();
        let expected = before.replacen(needle, "검토 완료", 1);

        let run = |answer: Option<usize>, save| {
            FORM_STORY_KIND.set(Some(story_label));
            let mut steps = VecDeque::from([
                ("저장된 반복 치환", 682), ("양식 머리말·꼬리말 선택", ok), ("본문 반복 치환", ok),
            ]);
            if let Some(answer) = answer { steps.push_back(("업무 양식 사본 확인", answer)); }
            run_macro_steps(window, steps, Some((target.clone(), false)), save);
            assert!(FORM_STORY_KIND.take().is_none());
        };
        if count == 4 {
            let cramped = output_dir.join(format!("cramped-form.{extension}"));
            let bytes = std::fs::read(fixtures.join(format!("four-paragraph-cramped-{extension}.{extension}"))).unwrap();
            std::fs::write(&cramped, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, cramped.clone());
            let version = window.state.preview.borrow().document_version();
            run(None, false);
            assert_eq!(window.state.preview.borrow().document_version(), version);
            assert_eq!(window.state.preview.borrow().notice(),
                Some("현재 쪽에 직접 지정된 머리말·꼬리말에서 문구와 표시 범위(최대 네 문단)를 확인하세요."));
            assert!(!target.exists());
            assert_eq!(std::fs::read(cramped).unwrap(), bytes);
            window.state.close_active_tab(window.hwnd);
        }
        window.state.open_document_path(window.hwnd, source.clone());
        let version = window.state.preview.borrow().document_version();
        if count == 3 {
            set_macro_test_index(1);
            run(None, false);
            set_macro_test_index(0);
            assert_eq!(window.state.preview.borrow().document_version(), version);
            assert!(!target.exists());
        }
        run(Some(IDCANCEL.0 as usize), false);
        assert_eq!(window.state.preview.borrow().document_version(), version);
        assert!(!target.exists());
        let (review_before, review_after) = MASTER_REVIEW.take().unwrap();
        assert!(review_before.ends_with(&before) && review_after.ends_with(&expected));
        run(Some(ok), true);
        assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
        let saved = editor.open_file(target.clone()).unwrap();
        assert_eq!(editor.direct_page_header_footer(saved, 0, kind), Ok(Some(owner)));
        let (after, after_styles) = editor.header_footer_form(saved, 0, owner).unwrap();
        assert_eq!(after, expected);
        assert_eq!(after_styles.len(), count);
        assert_eq!(before_styles[..count - 1], after_styles[..count - 1]);
        assert_eq!(editor.header_footer_form(saved, 0, sibling), Some(sibling_before));
        assert_eq!(even_footer(&editor, saved, owner.anchor.section), Some(even));
        assert_eq!(editor.header_footer_text(saved, even), Ok(even_before.as_str()));
        assert_eq!(editor.paragraph(saved, body), Ok(body_before.as_str()));
        assert_eq!(std::fs::read(source).unwrap(), source_bytes);
        window.state.close_active_tab(window.hwnd);
        window.state.close_active_tab(window.hwnd);
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_institution_body_form_fields_fill_saved_copy_without_editing_active_tab() {
    use jueony_editor_native::{CharacterFormat, FontWeight, FormatBodyText, TextPosition, business_form::BusinessFormTemplate};

    on_test_desktop("InstitutionBodyFields", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspace_directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_directory).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 양식 검토 A" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 양식 검토 B" }).unwrap();
        let other_workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        assert!(window.state.preview.borrow_mut().insert_character('별'));
        let tab = window.state.active_document_tab();
        let active = window.state.preview.borrow().document_version();
        let paragraph = Paragraph { section: 0, index: 0 };
        let first = "수신 {{부서}} · 안내 {{본문:안내}}";
        let second = "확인 {{부서}}";
        let values = "안내=격리 검토 완료\r\n부서=업무팀";
        let ok = IDOK.0 as usize;
        let cancel = IDCANCEL.0 as usize;
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let source = scratch.path().join(format!("instituted.{extension}"));
            let target = scratch.path().join(format!("institution-copy.{extension}"));
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: first,
            }).unwrap();
            let split = editor.split_paragraph(version, TextPosition { paragraph, byte: first.len() }).unwrap();
            let other = split.caret.paragraph;
            let version = editor.replace_text(ReplaceText {
                version: split.version, range: TextRange { paragraph: other, bytes: 0..0 }, replacement: second,
            }).unwrap();
            let version = editor.set_body_character_format(FormatBodyText {
                version, range: TextRange { paragraph, bytes: 0..first.len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let bytes = editor.encode_document(version, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let discovered = BusinessFormTemplate::open(source.clone()).unwrap().discover_body_fields().unwrap();
            assert_eq!(discovered.value_lines(), "부서=\r\n안내=");
            assert!(discovered.parse_values("부서=업무팀").is_err());
            assert!(discovered.parse_values(&format!("{values}\r\n부서=중복")).is_err());
            assert!(discovered.parse_values(&format!("{values}\r\n알 수 없음=추가")).is_err());

            let run = |review_answer: usize, save_dialog| {
                DOCUMENT_OPEN_REQUEST.set(Some(source.clone()));
                set_macro_test_input(Some(values));
                drive_macro_steps(&window, VecDeque::from([
                    ("기관 양식 항목 입력", ok), ("기관 양식 항목 확인", review_answer),
                ]), Some((target.clone(), false)), save_dialog, || unsafe {
                    SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::FillBodyFormFields as usize)), None)
                });
                set_macro_test_input(None);
                assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
            };
            let assert_active = || {
                assert_eq!(window.state.active_document_tab(), tab);
                let preview = window.state.preview.borrow();
                assert_eq!(preview.document_version(), active);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, "별");
                assert!(preview.has_unsaved_changes());
            };
            run(cancel, false);
            let (before, after) = MASTER_REVIEW.take().unwrap();
            assert!(before.ends_with("수신 {{부서}} · 안내 {{본문:안내}}\r\n확인 {{부서}}"));
            assert_eq!(after, "수신 업무팀 · 안내 격리 검토 완료\r\n확인 업무팀");
            assert_active();
            assert!(!target.exists());

            let directory = workspace_directory.clone();
            before_macro_review_response(move || {
                WorkspaceStore::open(&directory).unwrap()
                    .apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
            });
            run(ok, false);
            assert_eq!(window.state.preview.borrow().notice(), Some("검토 중 업무가 바뀌었습니다. 양식을 다시 선택하세요."));
            assert_active();
            assert!(!target.exists());
            workspaces = WorkspaceStore::open(&workspace_directory).unwrap();
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

            let revision = workspaces.state().revision();
            let directory = workspace_directory.clone();
            let held = std::rc::Rc::new(RefCell::new(None));
            let during_publish = held.clone();
            before_macro_review_response(move || {
                let guard = WorkspaceStore::open(&directory).unwrap()
                    .guard_workspace_activation(workspace.get(), revision).unwrap();
                during_publish.replace(Some(guard));
            });
            run(ok, true);
            assert_eq!(window.state.preview.borrow().notice(), Some("업무 상태를 고정할 수 없어 양식 사본을 저장하지 않았습니다."));
            assert_active();
            assert!(!target.exists());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            drop(held.borrow_mut().take().expect("peer lock was held during publication"));

            let retired = source.with_extension("retired");
            let old = retired.clone();
            let replaced = source.clone();
            before_macro_review_response(move || {
                std::fs::rename(&replaced, &old).unwrap();
                std::fs::copy(&old, &replaced).unwrap();
            });
            run(ok, true);
            assert_active();
            assert!(!target.exists());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(retired, &source).unwrap();

            run(ok, true);
            assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
            let reopened = editor.open_file(target.clone()).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("수신 업무팀 · 안내 격리 검토 완료"));
            assert_eq!(editor.paragraph(reopened, other), Ok("확인 업무팀"));
            let at = TextPosition { paragraph, byte: "수신 ".len() };
            assert_eq!(editor.body_character_format_at(reopened, at).unwrap().weight, FontWeight::Bold);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            window.state.close_active_tab(window.hwnd);
            assert_active();
            #[cfg(feature = "model-loopback-tests")]
            exercise_local_form_suggestions(&window, &source, &bytes, extension);
            assert_active();
            exercise_table_body_form(&window, scratch.path(), format, extension);
            assert_active();
            exercise_story_body_form(&window, scratch.path(), format, extension, false);
            assert_active();
            exercise_story_body_form(&window, scratch.path(), format, extension, true);
            assert_active();
            exercise_merged_table_form(&window, scratch.path(), format, extension);
            assert_active();
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

fn exercise_table_body_form(window: &Window, directory: &Path, format: DocumentFormat, extension: &str) {
    use rhwp_wrap::{
        BodyParagraph, CellParagraph as WrapperCell, CellTextRange as WrapperRange, DocumentEdit, NewDocument,
        TextPosition as WrapperPosition, TextRange as WrapperTextRange,
    };
    use jueony_editor_native::{CellParagraph, business_form::BusinessFormTemplate};

    let body = BodyParagraph { section: 0, paragraph: 0 };
    let header = "수신 {{부서}}";
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    fixture.apply(DocumentEdit::ReplaceText { range: WrapperTextRange { paragraph: body, bytes: 0..0 }, replacement: header }).unwrap();
    fixture.apply(DocumentEdit::InsertTable {
        at: WrapperPosition { paragraph: body, byte: header.len() }, rows: 2, columns: 2,
    }).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 1 };
    let table = fixture.tables_in_paragraph(anchor).unwrap()[0];
    for (row, column, value) in [
        (0, 0, "담당 {{부서}}"), (0, 1, "검토 {{본문:안내}}"),
        (1, 0, "회신 {{부서}}"), (1, 1, "확인란 보존"),
    ] {
        let paragraph = WrapperCell { table, row, column, paragraph: 0 };
        fixture.replace_cell_text(WrapperRange { paragraph, bytes: 0..0 }, value).unwrap();
    }
    let wrapper_format = if format == DocumentFormat::Hwp { rhwp_wrap::DocumentFormat::Hwp } else { rhwp_wrap::DocumentFormat::Hwpx };
    let bytes = fixture.encode(wrapper_format).unwrap();
    let two_paragraph_seed = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
    let source = directory.join(format!("institution-table.{extension}"));
    let rejected = directory.join(format!("institution-unsupported-table.{extension}"));
    let target = directory.join(format!("institution-table-copy.{extension}"));
    std::fs::write(&source, &bytes).unwrap();
    fixture.set_table_page_break(table, rhwp_wrap::TablePageBreak::Row).unwrap();
    let unsupported_bytes = fixture.encode(wrapper_format).unwrap();
    std::fs::write(&rejected, &unsupported_bytes).unwrap();
    let discovered = BusinessFormTemplate::open(source.clone()).unwrap().discover_body_fields().unwrap();
    assert_eq!(discovered.value_lines(), "부서=\r\n안내=");
    let current = window.state.active_document_tab();
    let invoke = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::FillBodyFormFields as usize)), None) };

    DOCUMENT_OPEN_REQUEST.set(Some(rejected.clone()));
    drive_macro_steps(window, VecDeque::new(), Some((target.clone(), false)), false, invoke);
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    assert_eq!(window.state.active_document_tab(), current);
    assert!(!target.exists());
    assert_eq!(std::fs::read(rejected).unwrap(), unsupported_bytes);

    DOCUMENT_OPEN_REQUEST.set(Some(source.clone()));
    set_macro_test_input(Some("부서=업무팀\r\n안내=다음 회의"));
    drive_macro_steps(window, VecDeque::from([
        ("기관 양식 항목 입력", IDOK.0 as usize), ("기관 양식 항목 확인", IDOK.0 as usize),
    ]), Some((target.clone(), false)), true, invoke);
    set_macro_test_input(None);
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    let (_, after) = MASTER_REVIEW.take().unwrap();
    assert!(after.contains("수신 업무팀") && after.contains("표 2행 1열 · 회신 업무팀"));
    assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));

    let mut editor = jueony_editor_native::open();
    let saved = editor.open_file(target).unwrap();
    assert_eq!(editor.paragraph(saved, Paragraph { section: 0, index: 0 }), Ok("수신 업무팀"));
    let table = editor.tables(saved, Paragraph { section: anchor.section, index: anchor.paragraph }).unwrap()[0];
    for (row, column, expected) in [
        (0, 0, "담당 업무팀"), (0, 1, "검토 다음 회의"),
        (1, 0, "회신 업무팀"), (1, 1, "확인란 보존"),
    ] {
        assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row, column, paragraph: 0 }), Ok(expected));
    }
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    window.state.close_active_tab(window.hwnd);
    assert_eq!(window.state.active_document_tab(), current);
    exercise_two_paragraph_table_form(window, directory, wrapper_format, extension, &two_paragraph_seed);
}

fn exercise_two_paragraph_table_form(
    window: &Window, directory: &Path, format: rhwp_wrap::DocumentFormat, extension: &str, seed: &[u8],
) {
    use jueony_editor_native::business_form::BusinessFormTemplate;
    use rhwp_wrap::{BodyParagraph, CellParagraph};
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    let source_bytes = |first: &str, three: bool| {
        let mut archive = ZipArchive::new(Cursor::new(seed)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        let mut updated = false;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
            if entry.name() != "Contents/section0.xml" {
                std::io::copy(&mut entry, &mut output).unwrap();
                continue;
            }
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let marker = "검토 {{본문:안내}}";
            assert_eq!(xml.matches(marker).count(), 1);
            let start = xml.find(marker).unwrap();
            xml.replace_range(start..start + marker.len(), first);
            let paragraph_end = start + xml[start..].find("</hp:p>").unwrap() + "</hp:p>".len();
            assert!(xml[paragraph_end..].starts_with("</hp:subList>"));
            let next = |id, text| format!(r#"<hp:p id="{id}" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run></hp:p>"#);
            let mut paragraphs = next(949, marker);
            if three { paragraphs.push_str(&next(950, "셋째 문단")); }
            xml.insert_str(paragraph_end, &paragraphs);
            output.write_all(xml.as_bytes()).unwrap();
            updated = true;
        }
        assert!(updated);
        let bytes = output.finish().unwrap().into_inner();
        rhwp_wrap::open_document(&bytes).unwrap().encode(format).unwrap()
    };
    let first = "앞🙂 문단 보존";
    let bytes = source_bytes(first, false);
    let source = directory.join(format!("institution-cell-two-paragraphs.{extension}"));
    let output = directory.join(format!("institution-cell-two-copy.{extension}"));
    std::fs::write(&source, &bytes).unwrap();
    for (bad_first, three, name) in [("{{본문:금지}}", false, "wrong-paragraph"), (first, true, "three-paragraphs")] {
        let rejected = directory.join(format!("institution-cell-{name}.{extension}"));
        let wrong_bytes = source_bytes(bad_first, three);
        std::fs::write(&rejected, &wrong_bytes).unwrap();
        assert!(BusinessFormTemplate::open(rejected.clone()).unwrap().discover_body_fields().is_err());
        assert_eq!(std::fs::read(rejected).unwrap(), wrong_bytes);
    }
    let discovered = BusinessFormTemplate::open(source.clone()).unwrap().discover_body_fields().unwrap();
    assert_eq!(discovered.value_lines(), "부서=\r\n안내=");
    let active = window.state.active_document_tab();
    let version = window.state.preview.borrow().document_version();
    DOCUMENT_OPEN_REQUEST.set(Some(source.clone()));
    set_macro_test_input(Some("부서=업무팀\r\n안내=다음 회의"));
    drive_macro_steps(window, VecDeque::from([
        ("기관 양식 항목 입력", IDOK.0 as usize), ("기관 양식 항목 확인", IDOK.0 as usize),
    ]), Some((output.clone(), false)), true, || unsafe {
        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::FillBodyFormFields as usize)), None)
    });
    set_macro_test_input(None);
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    let (before, after) = MASTER_REVIEW.take().unwrap();
    let label = format!("표 1행 2열 1문단 · {first}");
    assert!(before.contains(&label) && after.contains(&label));
    assert!(before.contains("표 1행 2열 2문단 · 검토 {{본문:안내}}"));
    assert!(after.contains("표 1행 2열 2문단 · 검토 다음 회의"));

    let original = rhwp_wrap::open_document(&bytes).unwrap();
    let reopened = rhwp_wrap::open_document(&std::fs::read(&output).unwrap()).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 1 };
    let table = reopened.tables_in_paragraph(anchor).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    let before_grid = original.flat_table_form().unwrap();
    let after_grid = reopened.flat_table_form().unwrap();
    assert!(before_grid.same_grid(&after_grid));
    assert_eq!(reopened.cell_paragraph_text(cell), Ok(first));
    assert_eq!(reopened.cell_paragraph_text(CellParagraph { paragraph: 1, ..cell }), Ok("검토 다음 회의"));
    assert_eq!(reopened.cell_paragraph_text(CellParagraph { row: 1, ..cell }), Ok("확인란 보존"));
    assert_eq!(reopened.cell_paragraph_text(CellParagraph { row: 1, column: 0, ..cell }), Ok("회신 업무팀"));
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    assert_eq!(window.state.preview.borrow().file_path(), Some(output.as_path()));
    window.state.close_active_tab(window.hwnd);
    assert_eq!(window.state.active_document_tab(), active);
    assert_eq!(window.state.preview.borrow().document_version(), version);
    println!("{extension}: narrative marker in second paragraph, exact frame and ordinary siblings preserved");
}

fn exercise_merged_table_form(window: &Window, directory: &Path, format: DocumentFormat, extension: &str) {
    use jueony_editor_native::{CellParagraph, business_form::BusinessFormTemplate};
    use rhwp_wrap::{BodyParagraph, CellParagraph as WrapCell, CellTextRange as WrapCellRange, DocumentEdit,
        NewDocument, TextPosition as WrapPosition, TextRange as WrapRange};

    let body = BodyParagraph { section: 0, paragraph: 0 };
    let anchor = Paragraph { section: 0, index: 1 };
    let body_text = "본문 {{부서}}";
    let wrapper_format = match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    };
    let make_fixture = |covered_text: &str| {
        let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: WrapRange { paragraph: body, bytes: 0..0 }, replacement: body_text,
        }).unwrap();
        document.apply(DocumentEdit::InsertTable {
            at: WrapPosition { paragraph: body, byte: body_text.len() }, rows: 2, columns: 2,
        }).unwrap();
        let table = document.tables_in_paragraph(BodyParagraph { section: anchor.section, paragraph: anchor.index }).unwrap()[0];
        for (row, column, value) in [(0, 0, "담당 {{부서}} · {{본문:안내}}"), (0, 1, covered_text),
            (1, 0, "회신 {{부서}}"), (1, 1, "표 원문 보존")]
        {
            if value.is_empty() { continue; }
            let paragraph = WrapCell { table, row, column, paragraph: 0 };
            document.replace_cell_text(WrapCellRange { paragraph, bytes: 0..0 }, value).unwrap();
        }
        document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
        document.encode(wrapper_format).unwrap()
    };

    let source = directory.join(format!("institution-merged.{extension}"));
    let unsupported = directory.join(format!("institution-merged-multiparagraph.{extension}"));
    let target = directory.join(format!("institution-merged-copy.{extension}"));
    let source_bytes = make_fixture("");
    let unsupported_bytes = make_fixture("둘째 {{부서}}");
    std::fs::write(&source, &source_bytes).unwrap();
    std::fs::write(&unsupported, &unsupported_bytes).unwrap();
    let discovered = BusinessFormTemplate::open(source.clone()).unwrap().discover_body_fields().unwrap();
    assert_eq!(discovered.value_lines(), "부서=\r\n안내=");
    let tab = window.state.active_document_tab();
    let version = window.state.preview.borrow().document_version();
    let invoke = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::FillBodyFormFields as usize)), None) };

    DOCUMENT_OPEN_REQUEST.set(Some(unsupported.clone()));
    drive_macro_steps(window, VecDeque::new(), Some((target.clone(), false)), false, invoke);
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    assert!(!target.exists());
    assert_eq!(window.state.active_document_tab(), tab);
    assert_eq!(window.state.preview.borrow().document_version(), version);
    assert_eq!(std::fs::read(unsupported).unwrap(), unsupported_bytes);

    DOCUMENT_OPEN_REQUEST.set(Some(source.clone()));
    set_macro_test_input(Some("부서=업무팀\r\n안내=다음 회의"));
    drive_macro_steps(window, VecDeque::from([
        ("기관 양식 항목 입력", IDOK.0 as usize), ("기관 양식 항목 확인", IDOK.0 as usize),
    ]), Some((target.clone(), false)), true, invoke);
    set_macro_test_input(None);
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    let (before, after) = MASTER_REVIEW.take().unwrap();
    assert!(before.contains("표 1행 1–2열 병합 셀 · 담당 {{부서}} · {{본문:안내}}"));
    assert!(after.contains("본문 업무팀") && after.contains("표 1행 1–2열 병합 셀 · 담당 업무팀 · 다음 회의"));
    assert!(after.contains("표 2행 1열 · 회신 업무팀"));

    let mut editor = jueony_editor_native::open();
    let original = editor.open_document(&source_bytes).unwrap();
    let saved = editor.open_file(target).unwrap();
    let table = editor.tables(saved, anchor).unwrap()[0];
    let primary = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    assert_eq!(editor.merged_primary_paragraph(saved, primary), Ok("담당 업무팀 · 다음 회의"));
    assert!(editor.merged_primary_paragraph(saved, CellParagraph { column: 1, ..primary }).is_err());
    assert_eq!(editor.merged_primary_paragraph_shape_ids(saved, primary), editor.merged_primary_paragraph_shape_ids(original, primary));
    assert_eq!(editor.paragraph(saved, Paragraph { section: 0, index: 0 }), Ok("본문 업무팀"));
    for (column, expected) in [(0, "회신 업무팀"), (1, "표 원문 보존")] {
        assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row: 1, column, paragraph: 0 }), Ok(expected));
    }
    let original_layout = editor.page_layout(original, 0..1).unwrap();
    let saved_layout = editor.page_layout(saved, 0..1).unwrap();
    assert_eq!(saved_layout.pages[0].merged_cells, original_layout.pages[0].merged_cells);
    assert_eq!(saved_layout.pages[0].table_cells, original_layout.pages[0].table_cells);
    assert_eq!(std::fs::read(source).unwrap(), source_bytes);
    window.state.close_active_tab(window.hwnd);
    assert_eq!(window.state.active_document_tab(), tab);
}

fn exercise_story_body_form(window: &Window, directory: &Path, format: DocumentFormat, extension: &str, with_table: bool) {
    use jueony_editor_native::{
        CellParagraph, CellTextRange, CharacterFormat, FontWeight, FormatBodyText, HeaderFooterKind::{Footer, Header},
        HeaderFooterPages, ReplaceCellText, ReplaceHeaderFooterText, TextPosition,
        business_form::BusinessFormTemplate,
    };

    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    let body = editor.split_paragraph(blank, TextPosition { paragraph: first, byte: 0 }).unwrap();
    let paragraph = body.caret.paragraph;
    let body_text = "본문 {{부서}}";
    let version = editor.replace_text(ReplaceText {
        version: body.version, range: TextRange { paragraph, bytes: 0..0 }, replacement: body_text,
    }).unwrap();
    let header = editor.create_header_footer(version, 0, Header, HeaderFooterPages::All).unwrap();
    let version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
        version: header.version, address: header.address, bytes: 0..0,
        replacement: "수신 {{부서}} · 안내 {{본문:안내}}",
    }).unwrap();
    let odd = editor.create_header_footer(version, 0, Footer, HeaderFooterPages::Odd).unwrap();
    let version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
        version: odd.version, address: odd.address, bytes: 0..0, replacement: "발신 {{부서}}",
    }).unwrap();
    let even = editor.create_header_footer(version, 0, Footer, HeaderFooterPages::Even).unwrap();
    let even_text = "짝수 쪽 원문";
    let mut version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
        version: even.version, address: even.address, bytes: 0..0, replacement: even_text,
    }).unwrap();
    let anchor = Paragraph { index: paragraph.index + 1, ..paragraph };
    if with_table {
        version = editor.set_body_character_format(FormatBodyText {
            version, range: TextRange { paragraph, bytes: 0..body_text.len() },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        version = editor.insert_table(version, TextPosition { paragraph, byte: body_text.len() }, 2, 2).unwrap();
        let table = editor.tables(version, anchor).unwrap()[0];
        for (row, column, replacement) in [(0, 0, "담당 {{부서}}"), (0, 1, "비고 {{본문:안내}}"), (1, 1, "표 원문")] {
            let paragraph = CellParagraph { table, row, column, paragraph: 0 };
            let range = CellTextRange { paragraph, bytes: 0..0 };
            version = editor.replace_cell_text(ReplaceCellText { version, range, replacement }).unwrap().version;
        }
    }
    let stem = if with_table { "institution-stories-table" } else { "institution-stories" };
    let source = directory.join(format!("{stem}.{extension}"));
    let hidden = directory.join(format!("{stem}-hidden.{extension}"));
    let target = directory.join(format!("{stem}-copy.{extension}"));
    let bytes = editor.encode_document(version, format).unwrap();
    std::fs::write(&source, &bytes).unwrap();
    let version = editor.replace_header_footer_text(ReplaceHeaderFooterText {
        version, address: even.address, bytes: 0..even_text.len(), replacement: "짝수 {{부서}}",
    }).unwrap();
    let hidden_bytes = editor.encode_document(version, format).unwrap();
    std::fs::write(&hidden, &hidden_bytes).unwrap();
    let discovered = BusinessFormTemplate::open(source.clone()).unwrap().discover_body_fields().unwrap();
    assert_eq!(discovered.value_lines(), "부서=\r\n안내=");
    let current = window.state.active_document_tab();
    let invoke = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::FillBodyFormFields as usize)), None) };

    DOCUMENT_OPEN_REQUEST.set(Some(hidden.clone()));
    drive_macro_steps(window, VecDeque::new(), Some((target.clone(), false)), false, invoke);
    assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    assert_eq!(window.state.active_document_tab(), current);
    assert_eq!(window.state.preview.borrow().notice(), Some("항목 ‘부서’에 화면에 표시되는 편집 대상을 지정하세요."));
    assert!(!target.exists());
    assert_eq!(std::fs::read(hidden).unwrap(), hidden_bytes);

    let run = |answer, save_expected| {
        DOCUMENT_OPEN_REQUEST.set(Some(source.clone()));
        set_macro_test_input(Some("부서=업무팀\r\n안내=다음 회의"));
        drive_macro_steps(window, VecDeque::from([
            ("기관 양식 항목 입력", IDOK.0 as usize), ("기관 양식 항목 확인", answer),
        ]), Some((target.clone(), false)), save_expected, invoke);
        set_macro_test_input(None);
        assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
    };
    run(IDCANCEL.0 as usize, false);
    let (_, after) = MASTER_REVIEW.take().unwrap();
    assert!(after.contains("본문 업무팀") && after.contains("모든 쪽 머리말 1문단 · 수신 업무팀 · 안내 다음 회의"));
    assert!(after.contains("홀수 쪽 꼬리말 1문단 · 발신 업무팀") && after.contains(even_text));
    if with_table {
        assert!(after.contains("표 1행 1열 · 담당 업무팀") && after.contains("표 1행 2열 · 비고 다음 회의"));
    }
    assert!(!target.exists());
    assert_eq!(window.state.active_document_tab(), current);
    run(IDOK.0 as usize, true);
    assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
    let saved = editor.open_file(target).unwrap();
    assert_eq!(editor.paragraph(saved, paragraph), Ok("본문 업무팀"));
    assert_eq!(editor.direct_page_header_footer(saved, 0, Header), Ok(Some(header.address)));
    assert_eq!(editor.direct_page_header_footer(saved, 0, Footer), Ok(Some(odd.address)));
    assert_eq!(editor.header_footer_text(saved, header.address), Ok("수신 업무팀 · 안내 다음 회의"));
    assert_eq!(editor.header_footer_text(saved, odd.address), Ok("발신 업무팀"));
    assert_eq!(editor.header_footer_text(saved, even.address), Ok(even_text));
    if with_table {
        let table = editor.tables(saved, anchor).unwrap()[0];
        for (row, column, expected) in [(0, 0, "담당 업무팀"), (0, 1, "비고 다음 회의"), (1, 0, ""), (1, 1, "표 원문")] {
            assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row, column, paragraph: 0 }), Ok(expected));
        }
        let at = TextPosition { paragraph, byte: "본문 ".len() };
        assert_eq!(editor.body_character_format_at(saved, at).unwrap().weight, FontWeight::Bold);
    }
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    window.state.close_active_tab(window.hwnd);
    assert_eq!(window.state.active_document_tab(), current);
}

#[cfg(feature = "model-loopback-tests")]
fn exercise_local_form_suggestions(window: &Window, source: &Path, original: &[u8], extension: &str) {
    use crate::model_job::{LOCAL_OFFLINE_ONLY, LOCAL_OFFLINE_REPLY};
    use serde_json::{Value, json};
    use std::sync::mpsc;
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GetWindowTextW};

    const MEMO: &str = "합성 메모: 자료 정리 완료";
    const MANUAL: &str = "수동 접수팀";
    const SUGGESTION: &str = "정리한 자료를 안내합니다.";
    struct Driver {
        case: &'static str,
        entered: bool,
        prompt: Option<String>,
        prefilled: Option<String>,
        comparison: Option<String>,
    }
    thread_local! { static FORM_AI: RefCell<Option<Driver>> = const { RefCell::new(None) }; }
    unsafe extern "system" fn answer(owner: HWND, _: u32, _: usize, _: u32) {
        let Some(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }).ok().filter(|popup| {
            *popup != owner && unsafe { GetWindow(*popup, GW_OWNER) }.ok() == Some(owner)
        }) else { return };
        let mut title = [0; 80];
        let len = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
        let title = String::from_utf16_lossy(&title[..len]);
        let read = |id| {
            let mut text = [0; 2_048];
            let len = unsafe { GetDlgItemTextW(popup, id, &mut text) } as usize;
            String::from_utf16_lossy(&text[..len])
        };
        let command = FORM_AI.with_borrow_mut(|driver| {
            let driver = driver.as_mut()?;
            let command = match title.as_str() {
                "기관 양식 항목 입력" if !driver.entered => {
                    driver.entered = true;
                    let _ = unsafe { SetDlgItemTextW(popup, 592, w!("안내=\r\n부서=수동 접수팀")) };
                    usize::from(crate::macro_dialog::SUGGEST_FORM)
                }
                "기관 양식 항목 입력" => {
                    driver.prefilled = Some(read(592));
                    IDCANCEL.0 as usize
                }
                "서술형 작성 메모" => {
                    let memo: Vec<_> = MEMO.encode_utf16().chain([0]).collect();
                    let _ = unsafe { SetDlgItemTextW(popup, 610, PCWSTR(memo.as_ptr())) };
                    IDOK.0 as usize
                }
                "OpenAI 호환 로컬 모델" => {
                    unsafe {
                        let _ = SetDlgItemTextW(popup, 111, w!("3210"));
                        let _ = SetDlgItemTextW(popup, 100, w!("synthetic-form-suggestion"));
                    }
                    IDOK.0 as usize
                }
                "빈 서술형 문구 로컬 전송 확인" => {
                    let exact = read(105) == "synthetic-form-suggestion"
                        && read(107) == "http://127.0.0.1:3210/v1/chat/completions";
                    driver.prompt = exact.then(|| read(106).replace("\r\n", "\n"));
                    if exact && driver.case != "decline" { IDOK.0 as usize } else { IDCANCEL.0 as usize }
                }
                "기관 양식 항목 확인" => {
                    driver.comparison = Some(read(109));
                    if driver.case == "approved" { IDOK.0 as usize } else { IDCANCEL.0 as usize }
                }
                _ => IDCANCEL.0 as usize,
            };
            Some(command)
        });
        if let Some(command) = command {
            unsafe { let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), None); }
        }
    }

    let owner = window.hwnd;
    let state = &window.state;
    let tab = state.active_document_tab();
    let active = state.preview.borrow().document_version();
    LOCAL_OFFLINE_ONLY.set(true);
    for case in ["decline", "manual-key", "duplicate-name", "source-replaced", "review-cancel", "approved"] {
        let output = source.with_extension(format!("{case}.{extension}"));
        FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
        DOCUMENT_OPEN_REQUEST.set(Some(source.to_owned()));
        FORM_AI.set(Some(Driver { case, entered: false, prompt: None, prefilled: None, comparison: None }));
        let (sent, observed) = mpsc::channel();
        LOCAL_OFFLINE_REPLY.set(Some(Box::new(move |payload| {
            sent.send(payload).unwrap();
            let fields = match case {
                "manual-key" => json!([{ "name":"부서", "value":"덮어쓰기" }]),
                "duplicate-name" => json!([{ "name":"안내", "value":"중복" }, { "name":"안내", "value":SUGGESTION }]),
                _ => json!([{ "name":"안내", "value":SUGGESTION }]),
            };
            json!({"choices":[{"message":{"role":"assistant","content":json!({"fields":fields}).to_string()},
                "finish_reason":"stop"}]}).to_string().into_bytes()
        })));
        let timer = unsafe { SetTimer(Some(owner), 786, 20, Some(answer)) };
        assert_ne!(timer, 0);
        unsafe { let _ = SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::FillBodyFormFields as usize)), None); }
        assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
        let prompt = FORM_AI.with_borrow(|driver| driver.as_ref().unwrap().prompt.clone()).expect("reviewed model, endpoint and prompt");
        let reviewed: Value = serde_json::from_str(prompt.split_once("\n\n").unwrap().1).unwrap();
        assert_eq!(reviewed, json!({"names":["안내"], "memo":MEMO}));
        for outside in [MANUAL, "수신", "{{본문:안내}}", "기관 양식"] { assert!(!prompt.contains(outside)); }

        if case == "decline" {
            assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Empty)));
            assert!(LOCAL_OFFLINE_REPLY.take().is_some());
        } else {
            let wire: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            assert_eq!(wire, json!({"model":"synthetic-form-suggestion","stream":false,"max_tokens":2048,
                "messages":[{"role":"user","content":prompt}]}));
            assert!(LOCAL_OFFLINE_REPLY.take().is_none());
            let retired = source.with_extension(format!("{extension}.form-original"));
            if case == "source-replaced" {
                std::fs::rename(source, &retired).unwrap();
                std::fs::write(source, original).unwrap();
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            let worker = loop {
                let worker = state.model_session.test_worker().unwrap();
                if worker.finished { break worker.id; }
                assert!(Instant::now() < deadline);
                std::thread::yield_now();
            };
            unsafe { let _ = SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
            if case == "source-replaced" {
                std::fs::rename(source, source.with_extension(format!("{extension}.form-copy"))).unwrap();
                std::fs::rename(retired, source).unwrap();
            }
        }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        let evidence = FORM_AI.take().unwrap();
        if case == "decline" { assert_eq!(evidence.prefilled.as_deref(), Some("부서=수동 접수팀\r\n안내=")); }
        let expected = format!("수신 {MANUAL} · 안내 {SUGGESTION}\r\n확인 {MANUAL}");
        assert_eq!(evidence.comparison.as_deref(), matches!(case, "review-cancel" | "approved").then_some(expected.as_str()));
        assert!(!state.model_session.has_request());
        assert!(state.pending_form_suggestions.borrow().is_none());
        assert_eq!(FORM_SAVE_REQUEST.take().is_none(), case == "approved");
        assert_eq!(output.exists(), case == "approved");
        if case == "approved" {
            let mut reopened = jueony_editor_native::open();
            let saved = reopened.open_file(output).unwrap();
            assert_eq!(reopened.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap(), format!("수신 {MANUAL} · 안내 {SUGGESTION}"));
            assert_eq!(reopened.paragraph(saved, Paragraph { section: 0, index: 1 }).unwrap(), format!("확인 {MANUAL}"));
            state.close_active_tab(owner);
        }
        assert_eq!(state.active_document_tab(), tab);
        assert_eq!(state.preview.borrow().document_version(), active);
        assert_eq!(std::fs::read(source).unwrap(), original);
        println!("{extension}/{case}: only requested blank narrative and memo in approved payload; original and active document intact");
    }
    LOCAL_OFFLINE_ONLY.set(false);
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_registered_business_form_reopens_and_rejects_changed_source() {
    use crate::model_dialog::RegisteredFormAction;
    use jueony_editor_native::macro_store::MacroStoreError;

    on_test_desktop("RegisteredBusinessForm", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspaces).unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let approve = IDOK.0 as usize;

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("등록 양식 {extension}") },
            ).unwrap() else { panic!("workspace creation") };
            let store = MacroStore::open(&macros).unwrap();
            store.save(workspace, "초기 업무", "상태표식", "${term}").unwrap();
            let snapshot = macros.join(format!("macro-definitions-{}.json", workspace.get()));
            let definition = || MacroStore::open(&macros).unwrap().list(workspace).unwrap().remove(0);
            let source = scratch.path().join(format!("registered.{extension}"));
            let new_source = scratch.path().join(format!("relinked.{extension}"));
            let target = scratch.path().join(format!("complete.{extension}"));
            let unexpected = scratch.path().join(format!("unexpected.{extension}"));
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let template = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "업무 본문 상태표식",
            }).unwrap();
            let source_bytes = editor.encode_document(template, format).unwrap();
            std::fs::write(&source, &source_bytes).unwrap();
            std::fs::write(&new_source, &source_bytes).unwrap();
            let unchanged_snapshot = std::fs::read(&snapshot).unwrap();
            let run_manage = |operation: Option<RegisteredFormAction>, picked: Option<&Path>, answer: Option<usize>| {
                DOCUMENT_OPEN_REQUEST.set(picked.map(Path::to_owned));
                let mut steps = VecDeque::from([("저장된 반복 치환", 683)]);
                if let Some(operation) = operation { steps.push_back(("등록 양식 관리", operation as usize)); }
                if let Some(answer) = answer { steps.push_back(("등록 양식 연결 확인", answer)); }
                run_macro_steps(&window, steps, Some((unexpected.clone(), false)), false);
                assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
            };

            run_manage(None, Some(&source), Some(IDCANCEL.0 as usize));
            assert_eq!(std::fs::read(&snapshot).unwrap(), unchanged_snapshot);
            assert!(definition().local_template().is_none());
            run_manage(None, Some(&source), Some(approve));
            let selected = definition();
            assert_eq!(selected.local_template().unwrap().path(), source.canonicalize().unwrap());
            assert!(matches!(MacroStore::preview_definition_export(&snapshot, workspace),
                Err(MacroStoreError::UnsupportedSchema(2))));
            store.rename_definition(workspace, &selected, "이름 변경한 업무").unwrap();
            let selected = definition();
            assert_eq!(selected.name(), "이름 변경한 업무");
            assert_eq!(selected.local_template().unwrap().path(), source.canonicalize().unwrap());

            FORM_REPLACEMENT_OVERRIDE.set(Some("확정: ${term}"));
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 683), ("등록 양식 관리", RegisteredFormAction::SaveCopy as usize),
                ("본문 반복 치환", approve), ("업무 양식 사본 확인", approve),
            ]), Some((target.clone(), false)), true);
            assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
            assert_eq!(window.state.preview.borrow().file_path(), Some(target.as_path()));
            let (before, after) = MASTER_REVIEW.take().unwrap();
            assert!(before.contains("이름 변경한 업무") && before.contains(source.file_name().unwrap().to_str().unwrap()));
            assert_eq!(after, "확정: 검토 완료");
            let saved = editor.open_file(target).unwrap();
            assert_eq!(editor.paragraph(saved, paragraph), Ok("업무 본문 확정: 검토 완료"));
            assert_eq!(std::fs::read(&source).unwrap(), source_bytes);
            window.state.close_active_tab(window.hwnd);

            let old_source = source.with_extension("original");
            std::fs::rename(&source, &old_source).unwrap();
            std::fs::copy(&old_source, &source).unwrap();
            run_manage(Some(RegisteredFormAction::SaveCopy), None, None);
            assert_eq!(window.state.preview.borrow().notice(),
                Some("등록한 양식 파일이 변경되었습니다. 등록 양식에서 다시 연결하세요."));
            assert_eq!(definition().local_template(), selected.local_template());
            assert!(!unexpected.exists());

            run_manage(Some(RegisteredFormAction::Relink), Some(&new_source), Some(approve));
            assert_eq!(definition().local_template().unwrap().path(), new_source.canonicalize().unwrap());
            run_manage(Some(RegisteredFormAction::Detach), None, Some(approve));
            assert!(definition().local_template().is_none());
            assert!(MacroStore::preview_definition_export(&snapshot, workspace).is_ok());
            for path in [&source, &old_source, &new_source] {
                assert_eq!(std::fs::read(path).unwrap(), source_bytes);
            }
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_basic_drafts_review_save_and_reopen_hwpx() {
    const REOPEN: &str = "JUEONY_NR23_G089_REOPEN";
    if std::env::var_os(REOPEN).is_some() {
        on_test_desktop("BasicDraftReopen", |_| {
            let profile = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(profile.path().to_owned()));
            let window = Window::create().unwrap();
            let path = PathBuf::from(std::env::var_os(REOPEN).unwrap());
            window.state.open_document_path(window.hwnd, path.clone());
            let view = window.state.preview.borrow();
            assert_eq!(view.file_path(), Some(path.as_path()));
            assert_eq!(view.paragraph_snapshot().unwrap().text, "연습용 기본 초안");
        });
        return;
    }
    on_test_desktop("BasicDrafts", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspaces).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 업무" }
        ).unwrap() else { panic!("workspace creation") };
        let macro_store = MacroStore::open(&macros).unwrap();
        macro_store.save(workspace, "기존 정의", "전", "후").unwrap();
        let original_revision = store.state().revision();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let original_tab = window.state.active_document_tab().unwrap();
        let occupied = scratch.path().join("occupied.hwpx");
        std::fs::write(&occupied, b"protected target").unwrap();
        for (button, values, expected) in [
            (625, "title=안내\r\nrecipient=업무팀\r\nrequest=회신\r\nenclosure=첫 붙임 📝\r\nenclosure2=둘째 붙임", "공문 · 제목: 안내 / 수신: 업무팀 / 요청: 회신 / 붙임 1: 첫 붙임 📝 / 붙임 2: 둘째 붙임"),
            (626, "title=정리\r\npurpose=정비\r\nschedule=11월", "계획 · 제목: 정리 / 목적: 정비 / 일정: 11월"),
            (627, "title=정리\r\nactivity=점검\r\noutcome=완료", "결과 보고 · 제목: 정리 / 수행 내용: 점검 / 결과: 완료"),
        ] {
            DRAFT_VALUES.set(Some(values.encode_utf16().chain([0]).collect()));
            let output = scratch.path().join(format!("draft-{button}.hwpx"));
            run_draft_menu(&window, button, Some(false), Some((output.clone(), true)));
            assert!(!output.exists());
            run_draft_menu(&window, button, Some(true), Some((occupied.clone(), false)));
            assert_eq!(std::fs::read(&occupied).unwrap(), b"protected target");
            assert_eq!(window.state.active_document_tab(), Some(original_tab));
            run_draft_menu(&window, button, Some(true), Some((output.clone(), false)));
            assert_ne!(window.state.active_document_tab(), Some(original_tab));
            assert_eq!(window.state.preview.borrow().file_path(), Some(output.as_path()));
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(output.clone()).unwrap();
            let paragraph = Paragraph { section: 0, index: 1 };
            assert_eq!(reader.paragraph(saved, paragraph).unwrap(), expected);
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "window::window_form_copy_test::native_basic_drafts_review_save_and_reopen_hwpx", "--ignored"])
                .env(REOPEN, &output).status().unwrap();
            assert!(result.success());
            window.state.close_active_tab(window.hwnd);
            assert_eq!(window.state.active_document_tab(), Some(original_tab));
        }
        store.refresh().unwrap();
        assert_eq!(store.state().revision(), original_revision);
        let definitions = macro_store.list(workspace).unwrap();
        assert_eq!(definitions.len(), 1);
        assert_eq!(definitions[0].name(), "기존 정의");
        assert_eq!(definitions[0].needle_template(), "전");
        assert_eq!(definitions[0].replacement_template(), "후");
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_background_recording_menu_round_trip() {
    use crate::find_dialog::FindDirection;
    use jueony_editor_native::{TextPosition, macro_replay::DocumentMacro};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT;

    on_test_desktop("BackgroundRecording", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspaces).unwrap();
        let macros = MacroStore::open(&macros).unwrap();
        let window = Window::create().unwrap();
        let open = |path: &Path| window.state.open_document_path(window.hwnd, path.to_owned());
        let current = || window.state.preview.borrow().current_solid_background(None).unwrap();
        let run = |command: usize, approval: Option<bool>| {
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if let Some(approved) = approval {
                if command == 630 {
                    steps.push_back(("구역 단색 배경 기록", IDOK.0 as usize));
                }
                steps.push_back(("구역 단색 배경 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, Some((scratch.path().join("unexpected.hwpx"), true)), false);
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            macros.save(workspace, "a-background", "old", "new").unwrap();
            let mut legacy = DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            macros.save_recording(workspace, "z-legacy", &legacy).unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 },
                replacement: "첫 구역둘째 구역",
            }).unwrap();
            let split = editor.insert_section_break(version, TextPosition { paragraph, byte: "첫 구역".len() }).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            editor.save_new_file(split.version, source.clone()).unwrap();
            let baseline = Sha256::digest(std::fs::read(&source).unwrap());
            open(&source);
            let initial = current();
            run(630, Some(false));
            assert_eq!(current(), initial);
            assert!(macros.load_recording(workspace, "a-background").unwrap().is_none());
            run(630, Some(true));
            let recorded = current();
            let color = Some([207, 229, 250]);
            assert_eq!(recorded.1, color);
            assert_eq!(recorded.0.0.revision, initial.0.0.revision + 1);
            assert!(macros.load_recording(workspace, "a-background").unwrap().is_some());
            run(631, None);
            assert_eq!(current(), recorded);

            let undo = || unsafe {
                SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), Some(LPARAM(0)));
            };
            undo();
            assert_eq!(current().1, initial.1);
            window.state.preview.borrow_mut().find_body("둘째 구역", FindDirection::Forward).unwrap();
            super::window_tabs_test::shortcut(&window.state, window.hwnd, VK_RIGHT.0, false, false);
            let other = current();
            assert_eq!(other.0.1.paragraph.section, 1);
            run(631, None);
            assert_eq!(current(), other);
            assert_eq!(window.state.preview.borrow().notice(), Some("현재 구역과 변경 전 단색 배경을 확인하세요."));

            open(&source);
            let untouched = current();
            run(631, Some(false));
            assert_eq!(current(), untouched);
            run(631, Some(true));
            assert_eq!(current().1, color);
            let output = scratch.path().join(format!("replayed.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert!(editor.encode_document(saved, format).is_ok());
            assert_eq!(editor.section_solid_background(saved, 0).unwrap(), color);
            assert_eq!(editor.section_solid_background(saved, 1).unwrap(), other.1);
            undo();
            assert_eq!(current().1, untouched.1);
            assert_eq!(Sha256::digest(std::fs::read(source).unwrap()), baseline);
            assert_eq!(macros.load_recording(workspace, "z-legacy").unwrap(), Some(legacy));
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_blank_table_recipe_creates_one_undoable_table() {
    use jueony_editor_native::CellParagraph;
    on_test_desktop("BlankTableRecipe", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspaces).unwrap();
        let macros = MacroStore::open(&macro_path).unwrap();
        let window = Window::create().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let run = |steps: &[(&str, usize)]| run_macro_steps(&window, steps.iter().copied().collect(),
            Some((scratch.path().join("unexpected.hwpx"), true)), false);
        let save = ("저장된 반복 치환", 632);
        let execute = ("저장된 반복 치환", 633);
        let inputs = ("표 만들기", IDOK.0 as usize);
        let review = |accept| ("빈 표 레시피 실행 확인", if accept { IDOK.0 } else { IDCANCEL.0 } as usize);
        let version = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;
        let mut previous_workspace = None;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            let name = "빈 표";
            if let Some(previous) = previous_workspace {
                assert!(macros.load_recording(previous, name).unwrap().is_some());
                assert!(macros.load_recording(workspace, name).unwrap().is_none());
            }
            previous_workspace = Some(workspace);
            macros.save(workspace, name, "기존", "정의").unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let source = scratch.path().join(format!("blank.{ext}"));
            editor.save_new_file(blank, source.clone()).unwrap();
            let baseline = std::fs::read(&source).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let before = version();
            run(&[execute]);
            assert_eq!(version(), before);
            TABLE_ROWS.set(0);
            run(&[save, inputs, ("표 만들기", IDCANCEL.0 as usize)]);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, name).unwrap().is_none());

            TABLE_ROWS.set(2);
            run(&[save, inputs]);
            let stored = macros.load_recording(workspace, name).unwrap().unwrap();
            run(&[save, inputs]);
            assert_eq!(macros.load_recording(workspace, name).unwrap(), Some(stored.clone()));
            TABLE_ROWS.set(3);
            run(&[save, inputs]);
            assert_eq!(macros.load_recording(workspace, name).unwrap(), Some(stored));
            assert_eq!(version(), before);
            assert_eq!(window.state.preview.borrow().notice(), Some("이 업무에 같은 이름의 반복 치환 정의가 있습니다."));
            run(&[execute, review(false)]);
            assert_eq!(version(), before);
            run(&[execute, review(true)]);
            let applied = version();
            assert_eq!(applied.revision, before.revision + 1);
            run(&[execute]);
            assert_eq!(version(), applied);
            let output = scratch.path().join(format!("table.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            let table = editor.tables(reopened, paragraph).unwrap()[0];
            assert!(editor.encode_document(reopened, format).is_ok());
            assert_eq!(editor.cell_paragraph(reopened, CellParagraph { table, row: 1, column: 1, paragraph: 0 }), Ok(""));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            let undone = version();
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, "");
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), baseline);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_cell_recording_replays_in_both_formats_and_rejects_complex_cell() {
    use jueony_editor_native::{CellParagraph, CellTextRange, ReplaceCellText, TableSpanEdit, TextPosition};
    use jueony_editor_native::{macro_recipe::MacroRecipeError, macro_replay::ReplayError};
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};

    on_test_desktop("RecordedCell", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&macro_path).unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        let paragraph = Paragraph { section: 0, index: 0 };
        let run = |steps: &[(&str, usize)]| run_macro_steps(&window, steps.iter().copied().collect(),
            Some((scratch.path().join("unexpected.hwpx"), true)), false);
        let record_action = ("저장된 반복 치환", 619);
        let replay_action = ("저장된 반복 치환", 634);
        let input = ("본문 반복 치환", IDOK.0 as usize);
        let review = |accept| ("표 셀 반복 치환 확인", if accept { IDOK.0 } else { IDCANCEL.0 } as usize);
        let click = |merged| super::window_tabs_test::click_table_cell(&window, 0, 0, merged);
        let version = || window.state.preview.borrow().text_snapshot().unwrap().version;
        let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
        let mut previous_workspace = None;

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            let name = "셀 정의";
            macros.save(workspace, name, "원본", "${term}").unwrap();
            if let Some(previous) = previous_workspace {
                assert!(macros.load_recording(previous, name).unwrap().is_some());
                assert!(macros.load_recording(workspace, name).unwrap().is_none());
            }
            previous_workspace = Some(workspace);
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let table_version = editor.insert_table(blank, TextPosition { paragraph, byte: 0 }, 2, 2).unwrap();
            let table = editor.tables(table_version, paragraph).unwrap()[0];
            let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let filled = editor.replace_cell_text(ReplaceCellText {
                version: table_version, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement: "원본",
            }).unwrap().version;
            let source = scratch.path().join(format!("cell-source.{ext}"));
            let twin = scratch.path().join(format!("cell-twin.{ext}"));
            editor.save_new_file(filled, source.clone()).unwrap();
            let baseline = std::fs::read(&source).unwrap();
            std::fs::write(&twin, &baseline).unwrap();
            let merged = editor.edit_table_span(filled, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
            let complex = scratch.path().join(format!("merged.{ext}"));
            editor.save_new_file(merged, complex.clone()).unwrap();
            let complex_bytes = std::fs::read(&complex).unwrap();

            window.state.open_document_path(window.hwnd, source.clone());
            click(false);
            let before = version();
            let lock = macro_path.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let blocker = std::os::windows::fs::OpenOptionsExt::share_mode(
                std::fs::OpenOptions::new().write(true).create(true).truncate(false), 0,
            ).open(lock).unwrap();
            run(&[record_action, input, review(true)]);
            drop(blocker);
            assert_eq!(version(), before);
            assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, "원본");
            assert!(macros.load_recording(workspace, name).unwrap().is_none());
            undo();
            assert_eq!(version(), before);
            run(&[record_action, input, review(true)]);
            assert_eq!(version().revision, before.revision + 1);
            let saved_record = macros.load_recording(workspace, name).unwrap().unwrap();
            undo();
            click(false);

            let foreign = window.state.preview.borrow().preview_recorded_cell(&saved_record).unwrap().approve();
            assert!(window.state.create_document_tab(window.hwnd, Some(twin.clone())));
            click(false);
            let other = version();
            assert!(matches!(window.state.preview.borrow_mut().apply_cell_macro(foreign),
                Err(ReplayError::Recipe(MacroRecipeError::StaleDocument))));
            assert_eq!(version(), other);
            window.state.close_active_tab(window.hwnd);

            assert!(window.state.create_document_tab(window.hwnd, Some(complex.clone())));
            click(true);
            let rejected = version();
            run(&[replay_action]);
            assert_eq!(version(), rejected);
            assert_eq!(std::fs::read(complex).unwrap(), complex_bytes);
            window.state.close_active_tab(window.hwnd);

            click(false);
            let before = version();
            run(&[replay_action, review(false)]);
            assert_eq!(version(), before);
            run(&[replay_action, review(true)]);
            assert_eq!(version().revision, before.revision + 1);
            let output = scratch.path().join(format!("cell-replayed.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.cell_paragraph(reopened, target), Ok("검토 완료"));
            assert!(editor.encode_document(reopened, format).is_ok());
            undo();
            let undone = version();
            assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, "원본");
            undo();
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), baseline);
            assert_eq!(macros.load_recording(workspace, name).unwrap(), Some(saved_record));
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_center_paragraph_recipe_replays_with_one_undo() {
    use jueony_editor_native::{ParagraphAlignment, macro_recipe::MacroRecipeError, macro_replay::ReplayError};

    on_test_desktop("RecordedParagraph", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&macro_path).unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let command = |menu| unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None); };
        let run = |button, accept: Option<bool>| {
            let mut steps = VecDeque::from([("저장된 반복 치환", button)]);
            if let Some(accept) = accept {
                steps.push_back(("문단 정렬 확인", if accept { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, Some((scratch.path().join("unexpected.hwpx"), true)), false);
        };
        let version = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            let name = "문단 정의";
            macros.save(workspace, name, "전", "후").unwrap();
            let mut editor = jueony_editor_native::open();
            let fixture = |editor: &mut jueony_editor_native::Jueony, file: &str, text: &str| {
                let blank = editor.create_document().unwrap();
                let version = editor.replace_text(ReplaceText {
                    version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
                }).unwrap();
                let version = editor.set_paragraph_alignment(version, paragraph, ParagraphAlignment::Left).unwrap();
                let path = scratch.path().join(format!("{file}.{ext}"));
                editor.save_new_file(version, path.clone()).unwrap();
                path
            };
            let source = fixture(&mut editor, "source", "정렬 대상");
            let wrong = fixture(&mut editor, "wrong", "다른 문단");
            let baseline = std::fs::read(&source).unwrap();
            let twin = scratch.path().join(format!("twin.{ext}"));
            std::fs::write(&twin, &baseline).unwrap();

            window.state.open_document_path(window.hwnd, source.clone());
            let initial = version();
            command(MenuCommand::ParagraphCenter);
            assert_eq!(version().revision, initial.revision + 1);
            assert!(macros.load_recording(workspace, name).unwrap().is_none());
            window.state.open_document_path(window.hwnd, source.clone());
            let initial = version();
            run(635, Some(false));
            assert!(macros.load_recording(workspace, name).unwrap().is_none());
            run(635, Some(true));
            let record = macros.load_recording(workspace, name).unwrap().unwrap();
            assert_eq!(version(), initial);
            let path = macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let stored = std::fs::read(&path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&stored).unwrap()["schema"], 7);
            let WorkspaceChange::WorkspaceCreated(other) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("isolated-{ext}") },
            ).unwrap() else { panic!("workspace creation") };
            macros.save(other, name, "전", "후").unwrap();
            run(636, None);
            assert_eq!(version(), initial);
            assert!(macros.load_recording(other, name).unwrap().is_none());
            assert_eq!(std::fs::read(&path).unwrap(), stored);
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            let foreign = window.state.preview.borrow().preview_center_paragraph(&record).unwrap().approve();
            assert!(window.state.create_document_tab(window.hwnd, Some(twin)));
            let unchanged = version();
            assert!(matches!(window.state.preview.borrow_mut().apply_center_paragraph(foreign),
                Err(ReplayError::Recipe(MacroRecipeError::StaleDocument))));
            assert_eq!(version(), unchanged);
            window.state.close_active_tab(window.hwnd);

            assert!(window.state.create_document_tab(window.hwnd, Some(wrong.clone())));
            let wrong_version = version();
            run(636, None);
            run(635, Some(true));
            assert_eq!(version(), wrong_version);
            assert_eq!(macros.load_recording(workspace, name).unwrap(), Some(record.clone()));
            window.state.close_active_tab(window.hwnd);

            run(636, Some(false));
            assert_eq!(version(), initial);
            let stale = window.state.preview.borrow().preview_center_paragraph(&record).unwrap().approve();
            run(636, Some(true));
            let applied = version();
            assert_eq!(applied.revision, initial.revision + 1);
            assert!(matches!(window.state.preview.borrow_mut().apply_center_paragraph(stale),
                Err(ReplayError::Recipe(MacroRecipeError::StaleRevision))));
            assert_eq!(version(), applied);
            let output = scratch.path().join(format!("aligned.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert!(editor.encode_document(reopened, format).is_ok());
            assert_eq!(editor.paragraph_alignment(reopened, paragraph), Ok(ParagraphAlignment::Center));
            command(MenuCommand::Undo);
            let undone = version();
            command(MenuCommand::Undo);
            assert_eq!(version(), undone);
            assert!(window.state.preview.borrow().preview_center_paragraph(&record).is_ok());
            assert_eq!(std::fs::read(source).unwrap(), baseline);
            assert_eq!(std::fs::read(path).unwrap(), stored);
            for (choice, target) in [
                (1, ParagraphAlignment::Left), (2, ParagraphAlignment::Right),
                (3, ParagraphAlignment::Justify), (4, ParagraphAlignment::Distribute),
            ] {
                let name = format!("정렬 정의 {choice}");
                macros.save(workspace, &name, "전", "후").unwrap();
                let definitions = macros.list(workspace).unwrap();
                MACRO_INDEX.set(definitions.iter().position(|entry| entry.name() == name).unwrap());
                let pending = editor.create_document().unwrap();
                let seeded = editor.replace_text(ReplaceText {
                    version: pending, range: TextRange { paragraph, bytes: 0..0 }, replacement: "추가 정렬 대상",
                }).unwrap();
                let seeded = editor.set_paragraph_alignment(seeded, paragraph, ParagraphAlignment::Center).unwrap();
                let input = scratch.path().join(format!("alignment-{choice}.{ext}"));
                editor.save_new_file(seeded, input.clone()).unwrap();
                let bytes = std::fs::read(&input).unwrap();
                window.state.open_document_path(window.hwnd, input.clone());
                let initial = version();
                MACRO_ALIGNMENT_TARGET.set(Some(choice));
                run(635, Some(false));
                assert!(macros.load_recording(workspace, &name).unwrap().is_none());
                assert_eq!(version(), initial);
                run(635, Some(true));
                MACRO_ALIGNMENT_TARGET.set(None);
                let recipe = macros.load_recording(workspace, &name).unwrap().unwrap();
                assert_eq!(window.state.preview.borrow().preview_center_paragraph(&recipe).unwrap().target(), target);
                run(636, Some(false));
                assert_eq!(version(), initial);
                run(636, Some(true));
                assert_eq!(version().revision, initial.revision + 1);
                let target_file = scratch.path().join(format!("aligned-{choice}.{ext}"));
                window.state.preview.borrow_mut().save_new_file(target_file.clone()).unwrap();
                let saved = editor.open_file(target_file).unwrap();
                assert_eq!(editor.paragraph_alignment(saved, paragraph), Ok(target));
                command(MenuCommand::Undo);
                assert!(window.state.preview.borrow().preview_center_paragraph(&recipe).is_ok());
                let undone = version();
                command(MenuCommand::Undo);
                assert_eq!(version(), undone);
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                MACRO_INDEX.set(0);
            }
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_workspace_macro_rename_is_scoped_and_confirmed() {
    use jueony_editor_native::{
        TextPosition, business_form::BusinessFormTemplate, macro_replay::DocumentMacro,
        macro_store::{MacroStoreError, final_two_line::{FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording}},
    };
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    on_test_desktop("WorkspaceMacroRename", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
            else { panic!("workspace creation") };
        let WorkspaceChange::WorkspaceCreated(active) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "현재 업무" }).unwrap()
            else { panic!("workspace creation") };
        let store = MacroStore::open(&directory).unwrap();
        store.save(other, "원래", "다른", "업무").unwrap();
        let original = store.save(active, "원래", "전", "후").unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "전".len() };
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let seed = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: at.paragraph, bytes: 0..0 }, replacement: "전",
        }).unwrap();
        let source = scratch.path().join("rename-replay.hwpx");
        let original_bytes = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&source, &original_bytes).unwrap();
        let template = BusinessFormTemplate::open(source.clone()).unwrap();
        let binding = template.local_binding().unwrap();
        store.set_local_template(active, &original, Some((&template, &binding))).unwrap();
        let mut recipe = DocumentMacro::default();
        recipe.record_replace(&mut editor, ReplaceText {
            version: seed, range: TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte }, replacement: "후",
        }).unwrap();
        store.save_recording(active, "원래", &recipe).unwrap();
        store.save_recording(active, "이미 사용", &recipe).unwrap();
        let two_line = FinalTwoLineRecording {
            direction: FinalTwoLineDirection::Default, format: FinalTwoLineFormat::Hwpx,
            source: "원문".into(), lines: ["첫 줄".into(), "둘째 줄".into()],
            local_style: "본문".into(), english_style: String::new(), resolved_format: Some([1; 32]),
        };
        store.save_final_two_line_recording(active, "원래", &two_line).unwrap();
        store.save_final_two_line_recording(active, "바뀐 이름", &two_line).unwrap();
        let definition_path = directory.join(format!("macro-definitions-{}.json", active.get()));
        let ordinary_path = directory.join(format!("macro-definitions-{}.recordings.json", active.get()));
        let two_line_path = directory.join(format!("macro-definitions-{}.final-two-line-recordings.json", active.get()));
        let definitions = std::fs::read(&definition_path).unwrap();
        let ordinary_bytes = std::fs::read(&ordinary_path).unwrap();
        let two_line_bytes = std::fs::read(&two_line_path).unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let run = |command| run_macro_steps(&window, VecDeque::from([
            ("저장된 반복 치환", 673), ("업무 반복 치환 이름 변경", command),
        ]), None, true);
        run(IDCANCEL.0 as usize);
        assert_eq!(store.list(active).unwrap()[0].name(), "원래");
        set_macro_test_input(Some("이미 사용"));
        run(IDOK.0 as usize);
        assert_eq!(std::fs::read(&definition_path).unwrap(), definitions);
        let held = OpenOptions::new().read(true).share_mode(1 | 2).open(&definition_path).unwrap();
        set_macro_test_input(Some("바뀐 이름"));
        run(IDOK.0 as usize);
        assert_eq!(std::fs::read(&definition_path).unwrap(), definitions);
        assert!(store.load_recording(active, "원래").unwrap().is_some());
        drop(held);
        run(IDOK.0 as usize);
        set_macro_test_input(None);
        let store = MacroStore::open(&directory).unwrap();
        let renamed = store.list(active).unwrap().remove(0);
        assert_eq!(renamed.name(), "바뀐 이름");
        assert_eq!(renamed.needle_template(), "전");
        assert_eq!(renamed.local_template(), Some(&binding));
        assert_eq!(store.list(other).unwrap()[0].name(), "원래");
        assert_eq!(std::fs::read(&ordinary_path).unwrap(), ordinary_bytes);
        assert_eq!(std::fs::read(&two_line_path).unwrap(), two_line_bytes);
        assert_eq!(store.load_recording(active, "바뀐 이름").unwrap().as_ref(), Some(&recipe));
        assert!(store.load_recording(active, "원래").unwrap().is_none());
        assert!(matches!(store.save(active, "원래", "다른", "문구"), Err(MacroStoreError::RecordingNameReserved)));
        assert!(matches!(store.remove(active, &renamed), Err(MacroStoreError::RemoveRecordingFirst)));
        assert_eq!(store.load_final_two_line_recording(active, "원래").unwrap(), Some(two_line.clone()));
        assert_eq!(store.load_final_two_line_recording(active, "바뀐 이름").unwrap(), Some(two_line));
        let exchange = scratch.path().join("renamed-manual.json");
        store.export_manual_recording(active, "바뀐 이름", &recipe, &exchange).unwrap();
        let export = MacroStore::preview_manual_import(&exchange, active).unwrap();
        assert_eq!(export.name(), "바뀐 이름");
        assert!(matches!(MacroStore::preview_definition_export(&definition_path, active),
            Err(MacroStoreError::UnsupportedSchema(3))));

        window.state.open_document_path(window.hwnd, source.clone());
        window.state.preview.borrow_mut().return_from_story(at);
        run_macro_steps(&window, VecDeque::from([
            ("저장된 반복 치환", 629), ("본문 선택 치환 확인", IDOK.0 as usize),
        ]), None, true);
        assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, "전후");
        assert_eq!(std::fs::read(source).unwrap(), original_bytes);
        let deletion = store.review_recording_removal(&renamed).unwrap().unwrap();
        store.remove_reviewed_recording(deletion).unwrap();
        assert!(store.remove(active, &renamed).unwrap());
        assert!(store.load_recording(active, "원래").unwrap().is_none());
        assert_eq!(std::fs::read(two_line_path).unwrap(), two_line_bytes);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_workspace_recording_delete_keeps_definition_and_same_name_two_line_recording() {
    use jueony_editor_native::{
        macro_replay::DocumentMacro,
        macro_store::final_two_line::{FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording},
    };
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    on_test_desktop("WorkspaceRecordingDelete", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
            else { panic!("workspace creation") };
        let WorkspaceChange::WorkspaceCreated(active) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "현재 업무" }).unwrap()
            else { panic!("workspace creation") };
        let store = MacroStore::open(&directory).unwrap();
        let name = "선택한 정의";
        let retained = "유지할 정의";
        for (workspace, name) in [(active, name), (active, retained), (other, name)] {
            store.save(workspace, name, "전", "후").unwrap();
        }
        let mut recipe = DocumentMacro::default();
        recipe.add_replacement("전", "후").unwrap();
        for (workspace, name) in [(active, name), (active, retained), (other, name)] {
            store.save_recording(workspace, name, &recipe).unwrap();
        }
        let two_line = FinalTwoLineRecording {
            direction: FinalTwoLineDirection::Default, format: FinalTwoLineFormat::Hwpx,
            source: "원문".into(), lines: ["첫 줄".into(), "둘째 줄".into()],
            local_style: "본문".into(), english_style: String::new(), resolved_format: Some([1; 32]),
        };
        store.save_final_two_line_recording(active, name, &two_line).unwrap();
        let path = |workspace: jueony_editor_native::workspaces::WorkspaceId, suffix| {
            directory.join(format!("macro-definitions-{}.{suffix}", workspace.get()))
        };
        let records = path(active, "recordings.json");
        let before = std::fs::read(&records).unwrap();
        let protected = [path(active, "json"), path(active, "final-two-line-recordings.json"), path(other, "recordings.json")]
            .map(|path| {
                let bytes = std::fs::read(&path).unwrap();
                (path, bytes)
            });
        let window = Window::create().unwrap();
        let version = window.state.preview.borrow().document_version();
        set_macro_test_index(store.list(active).unwrap().iter().position(|entry| entry.name() == name).unwrap());
        let run = |answer| run_macro_steps(&window, VecDeque::from([
            ("저장된 반복 치환", 677), ("업무 기록 삭제", answer),
        ]), None, true);

        run(IDNO.0 as usize);
        assert_eq!(std::fs::read(&records).unwrap(), before);

        let replaced = records.clone();
        BEFORE_RECORDING_DELETE.set(Some(Box::new(move || {
            let retired = replaced.with_extension("retired");
            std::fs::rename(&replaced, &retired).unwrap();
            std::fs::copy(retired, replaced).unwrap();
        })));
        run(IDYES.0 as usize);
        assert!(BEFORE_RECORDING_DELETE.take().is_none());
        assert_eq!(window.state.preview.borrow().notice(), Some("승인한 업무 기록이 바뀌었습니다. 목록을 다시 확인하세요."));
        assert_eq!(std::fs::read(&records).unwrap(), before);

        let blocker = OpenOptions::new().read(true).share_mode(1).open(&records).unwrap();
        run(IDYES.0 as usize);
        assert_eq!(std::fs::read(&records).unwrap(), before);
        drop(blocker);

        run(IDYES.0 as usize);
        assert_eq!(window.state.preview.borrow().notice(), Some("선택한 업무 기록을 삭제했습니다."));
        let reopened = MacroStore::open(&directory).unwrap();
        assert!(reopened.load_recording(active, name).unwrap().is_none());
        assert!(reopened.load_recording(active, retained).unwrap().as_ref() == Some(&recipe));
        assert!(reopened.load_recording(other, name).unwrap().as_ref() == Some(&recipe));
        assert!(reopened.load_final_two_line_recording(active, name).unwrap().as_ref() == Some(&two_line));
        for (path, bytes) in protected { assert_eq!(std::fs::read(path).unwrap(), bytes); }
        assert_eq!(window.state.preview.borrow().document_version(), version);
        set_macro_test_index(0);
        MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_workspace_body_recipes_keep_names_templates_and_values_isolated() {
    use jueony_editor_native::macro_replay::DocumentMacro;
    on_test_desktop("WorkspaceBodyRecipes", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&macro_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(first) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "첫 업무" },
        ).unwrap() else { panic!("workspace creation") };
        let WorkspaceChange::WorkspaceCreated(second) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "둘째 업무" },
        ).unwrap() else { panic!("workspace creation") };
        macros.save(first, "a-shared", "ONE", "${value}").unwrap();
        macros.save(second, "a-shared", "TWO", "${value}").unwrap();
        macros.save(second, "b-copy", "ONE", "${value}").unwrap();
        assert!(macros.save(second, "a-shared", "ONE", "${value}").is_err());
        let mut old_record = DocumentMacro::default();
        old_record.add_replacement("ONE", "${value}").unwrap();
        old_record.declare_variable("value", jueony_editor_native::macro_replay::VariableType::Text).unwrap();
        macros.save_recording(first, "legacy", &old_record).unwrap();
        assert!(macros.load_recording(second, "legacy").unwrap().is_none());
        let workspace_bytes = |id: jueony_editor_native::workspaces::WorkspaceId, suffix: &str| {
            std::fs::read(macro_path.join(format!("macro-definitions-{}.{suffix}", id.get()))).unwrap()
        };
        let first_defs = workspace_bytes(first, "json");
        let second_defs = workspace_bytes(second, "json");
        let first_records = workspace_bytes(first, "recordings.json");

        let window = Window::create().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let run = |index, values: &str, steps: &[(&str, usize)]| {
            MACRO_INDEX.set(index);
            DRAFT_VALUES.set(Some(values.encode_utf16().chain([0]).collect()));
            let mut actions = VecDeque::from([("저장된 반복 치환", 617)]);
            actions.extend(steps.iter().copied());
            run_macro_steps(&window, actions, Some((scratch.path().join("unexpected.hwpx"), true)), false);
        };
        let input = ("본문 반복 치환", IDOK.0 as usize);
        let review = |accept| ("본문 반복 치환 확인", if accept { IDOK.0 } else { IDCANCEL.0 } as usize);
        let command = |menu| unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None); };
        let current = || {
            let view = window.state.preview.borrow();
            let snapshot = view.paragraph_snapshot().unwrap();
            (snapshot.version, snapshot.text.to_owned())
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "ONE / TWO",
            }).unwrap();
            let source = scratch.path().join(format!("original.{ext}"));
            editor.save_new_file(version, source.clone()).unwrap();
            let baseline = std::fs::read(&source).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
            let initial = current();
            run(0, "", &[input, ("본문 반복 치환", IDCANCEL.0 as usize)]);
            assert_eq!(current(), initial);
            run(0, "value=ONE", &[input]);
            assert_eq!(current(), initial);
            run(0, "value=첫 값", &[input, review(false)]);
            assert_eq!(current(), initial);
            run(0, "value=첫 값", &[input, review(true)]);
            assert_eq!(current().1, "첫 값 / TWO");
            assert_eq!(current().0.revision, initial.0.revision + 1);

            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
            let changed = current();
            run(1, "value=복사 값", &[input]);
            assert_eq!(current(), changed);
            run(0, "value=둘째 값", &[input, review(true)]);
            assert_eq!(current().1, "첫 값 / 둘째 값");
            command(MenuCommand::Undo);
            assert_eq!(current().1, "첫 값 / TWO");
            command(MenuCommand::Undo);
            assert_eq!(current().1, "ONE / TWO");
            run(1, "value=복사 값", &[input, review(true)]);
            assert_eq!(current().1, "복사 값 / TWO");
            command(MenuCommand::Undo);
            assert_eq!(current().1, "ONE / TWO");
            command(MenuCommand::Redo);
            assert_eq!(current().1, "복사 값 / TWO");
            let output = scratch.path().join(format!("result.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert!(editor.encode_document(saved, format).is_ok());
            assert_eq!(editor.paragraph(saved, paragraph), Ok("복사 값 / TWO"));
            assert_eq!(std::fs::read(source).unwrap(), baseline);
        }
        assert_eq!(workspace_bytes(first, "json"), first_defs);
        assert_eq!(workspace_bytes(second, "json"), second_defs);
        assert_eq!(workspace_bytes(first, "recordings.json"), first_records);
        assert_eq!(macros.load_recording(first, "legacy").unwrap(), Some(old_record));
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_master_position_recording_menu_round_trip() {
    use crate::find_dialog::FindDirection;
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
    use jueony_editor_native::{PageLength, TextPosition};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT;

    const REPLAY_SOURCE: &str = "JUEONY_G088_REPLAY_SOURCE";
    const REPLAY_PROFILE: &str = "JUEONY_G088_REPLAY_PROFILE";
    if std::env::var_os(REPLAY_SOURCE).is_some() {
        on_test_desktop("MasterPositionFreshReplay", |_| {
            let source = PathBuf::from(std::env::var_os(REPLAY_SOURCE).unwrap());
            let profile = PathBuf::from(std::env::var_os(REPLAY_PROFILE).unwrap());
            MACRO_TEST_PROFILE.set(Some(profile));
            let original = std::fs::read(&source).unwrap();
            let window = Window::create().unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let current = || window.state.preview.borrow().current_master_position().unwrap();
            let before = current();
            assert_eq!(before.1, PageLength(1200));
            let run = |accepted| run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 638),
                ("바탕쪽 위치 기록 확인", if accepted { IDOK.0 } else { IDCANCEL.0 } as usize),
            ]), None, true);
            run(false);
            assert_eq!(current(), before);
            run(true);
            assert_eq!(current().0.0.revision, before.0.0.revision + 1);
            assert_eq!(current().1, PageLength(2600));
            let ext = source.extension().unwrap().to_str().unwrap();
            let output = source.with_file_name(format!("fresh-replay.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_file(output).unwrap();
            assert_eq!(reader.section_master_position(reopened, 0), Ok(PageLength(2600)));
            assert_eq!(reader.section_master_position(reopened, 1), Ok(PageLength(1200)));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(current().1, PageLength(1200));
            assert_eq!(std::fs::read(source).unwrap(), original);
        });
        return;
    }

    on_test_desktop("MasterPositionRecording", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let macros = MacroStore::open(&macro_path).unwrap();
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let open = |path: &Path| window.state.open_document_path(window.hwnd, path.to_owned());
        let current = || window.state.preview.borrow().current_master_position().unwrap();
        let run = |index, command, position: Option<&str>, approval| {
            MACRO_INDEX.set(index);
            DRAFT_VALUES.set(position.map(|x| x.encode_utf16().chain([0]).collect()));
            MASTER_REVIEW.set(None);
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if position.is_some() {
                steps.push_back(("바탕쪽 위치 기록", IDOK.0 as usize));
            }
            if let Some(approved) = approval {
                steps.push_back(("바탕쪽 위치 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
            let reviewed = MASTER_REVIEW.take();
            if approval.is_some() {
                assert_eq!(reviewed, Some(("구역 1 · 가로 위치 1200 HWPUNIT".into(), "구역 1 · 가로 위치 2600 HWPUNIT".into())));
            } else {
                assert!(reviewed.is_none());
            }
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            for name in ["a-master", "b-other-name"] {
                macros.save(workspace, name, "old", "new").unwrap();
            }
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let body = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫 구역둘째 구역",
            }).unwrap();
            let split = editor.insert_section_break(body, TextPosition { paragraph, byte: "첫 구역".len() }).unwrap();
            let first = editor.set_section_master_line(split.version, 0, Some("같은 바탕쪽")).unwrap();
            let seeded = editor.set_section_master_line(first, 1, Some("같은 바탕쪽")).unwrap();
            let source = scratch.path().join(format!("master-source.{ext}"));
            editor.save_new_file(seeded, source.clone()).unwrap();
            let baseline = std::fs::read(&source).unwrap();
            open(&source);
            let initial = current();
            run(0, 637, Some("999999999"), None);
            run(0, 637, Some("2600"), Some(false));
            assert_eq!(current(), initial);
            assert!(macros.load_recording(workspace, "a-master").unwrap().is_none());

            let service = std::rc::Rc::new(window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
            let during_review = service.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || assert!(during_review.start().unwrap()))));
            run(0, 637, Some("2600"), Some(true));
            assert!(window.state.tsf_is_composing());
            assert_eq!(window.state.preview.borrow().notice(), Some("현재 입력을 마친 뒤 바탕쪽 위치 기록을 다시 실행하세요."));
            assert_eq!(current(), initial);
            assert!(macros.load_recording(workspace, "a-master").unwrap().is_none());
            assert_eq!(std::fs::read(&source).unwrap(), baseline);
            service.end().unwrap();

            let path = macro_path.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let mut legacy = jueony_editor_native::macro_replay::DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            macros.save_recording(workspace, "legacy", &legacy).unwrap();
            let legacy_bytes = std::fs::read(&path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&legacy_bytes).unwrap()["schema"], 1);
            super::window_tabs_test::shortcut(&window.state, window.hwnd, VK_RIGHT.0, false, false);
            let caret = current().0.1;
            assert!(caret.byte > 0);
            let move_to = |x| {
                let (target, _) = current();
                assert!(window.state.preview.borrow_mut().apply_master_position(target, PageLength(x)).unwrap());
            };
            let history = |command: MenuCommand| unsafe {
                SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
            };
            for x in [1800, 1200, 1900] {
                move_to(x);
            }
            history(MenuCommand::Undo);
            let before_failure = current();
            assert_eq!(before_failure.0.1, caret);
            assert_eq!(before_failure.1, PageLength(1200));

            // Allow snapshots to be read while refusing replacement of the existing file.
            let blocker = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
            run(0, 637, Some("2600"), Some(true));
            assert_eq!(window.state.preview.borrow().notice(), Some("업무 기록을 저장하지 못해 위치 변경을 취소했습니다."));
            assert_eq!(current(), before_failure);
            assert_eq!(std::fs::read(&path).unwrap(), legacy_bytes);
            assert!(macros.load_recording(workspace, "a-master").unwrap().is_none());
            drop(blocker);
            history(MenuCommand::Undo);
            assert_eq!(current().1, PageLength(1800));
            history(MenuCommand::Redo);
            assert_eq!(current().1, PageLength(1200));
            history(MenuCommand::Redo);
            assert_eq!(current().1, PageLength(1900));
            history(MenuCommand::Undo);
            assert_eq!(current().1, PageLength(1200));

            run(0, 637, Some("2600"), Some(true));
            assert_eq!(current().1, PageLength(2600));
            let recording = std::fs::read(&path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&recording).unwrap()["schema"], 8);
            open(&source);
            let original = current();
            let competing_approval = window.state.preview.borrow()
                .preview_master_position_macro(original.0, PageLength(2600)).unwrap().approve();
            let definition = macros.list(workspace).unwrap().into_iter()
                .find(|definition| definition.name() == "a-master").unwrap();
            let losing = window.state.preview.borrow_mut().apply_master_position_macro(
                competing_approval, Some((&macros, &definition)),
            ).unwrap();
            assert!(matches!(losing, Err(jueony_editor_native::macro_store::MacroStoreError::NameInUse)));
            assert_eq!(current(), original);
            assert_eq!(std::fs::read(&path).unwrap(), recording);
            assert_eq!(macros.load_recording(workspace, "legacy").unwrap(), Some(legacy));
            run(0, 637, None, None);
            run(1, 638, None, None);
            assert_eq!(current(), original);

            window.state.preview.borrow_mut().find_body("둘째 구역", FindDirection::Forward).unwrap();
            super::window_tabs_test::shortcut(&window.state, window.hwnd, VK_RIGHT.0, false, false);
            let other = current();
            assert_eq!(other.0.1.paragraph.section, 1);
            assert_eq!(other.1, PageLength(1200));
            run(0, 638, None, None);
            assert_eq!(current(), other);

            let changed = editor.set_section_master_line(seeded, 0, Some("다른 원문")).unwrap();
            let wrong = scratch.path().join(format!("wrong-source.{ext}"));
            editor.save_new_file(changed, wrong.clone()).unwrap();
            open(&wrong);
            let different_text = current();
            run(0, 638, None, None);
            assert_eq!(current(), different_text);

            open(&source);
            let WorkspaceChange::WorkspaceCreated(isolated) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: &format!("isolated-{ext}") },
            ).unwrap() else { panic!("workspace creation") };
            macros.save(isolated, "a-master", "old", "new").unwrap();
            let untouched = current();
            run(0, 638, None, None);
            assert_eq!(current(), untouched);
            assert!(macros.load_recording(isolated, "a-master").unwrap().is_none());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

            run(0, 638, None, Some(false));
            assert_eq!(current(), untouched);
            run(0, 638, None, Some(true));
            assert_eq!(current().0.0.revision, untouched.0.0.revision + 1);
            let output = scratch.path().join(format!("master-result.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert!(editor.encode_document(saved, format).is_ok());
            assert_eq!(editor.section_master_position(saved, 0), Ok(PageLength(2600)));
            assert_eq!(editor.section_master_position(saved, 1), Ok(PageLength(1200)));
            assert_eq!(editor.section_master_line(saved, 0).unwrap().as_deref(), Some("같은 바탕쪽"));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(current().1, PageLength(1200));
            assert_eq!(std::fs::read(&source).unwrap(), baseline);
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "window::window_form_copy_test::native_master_position_recording_menu_round_trip", "--ignored"])
                .env(REPLAY_SOURCE, &source)
                .env(REPLAY_PROFILE, scratch.path())
                .status().unwrap();
            assert!(child.success(), "fresh {ext} menu replay");
            assert_eq!(std::fs::read(&path).unwrap(), recording);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_table_row_break_macro_approves_and_replays() {
    use jueony_editor_native::TextPosition;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
    on_test_desktop("TableRowBreakMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&directory).unwrap();
        let WorkspaceChange::WorkspaceCreated(id) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "표 행 나눔" },
        ).unwrap() else { panic!("workspace creation") };
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        macros.save(id, "여백", "원본", "변경").unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let seeded = editor.insert_table(blank, TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }, 2, 2).unwrap();
        let anchor = jueony_editor_native::Paragraph { section: 0, index: 0 };
        let table = editor.tables(seeded, anchor).unwrap()[0];
        let settings = editor.table_pagination(seeded, table).unwrap();
        let seeded = editor.set_table_pagination(seeded, table, jueony_editor_native::TablePagination {
            page_break: jueony_editor_native::TablePageBreak::None, ..settings
        }).unwrap();
        let source = scratch.path().join("source.hwpx");
        editor.save_new_file(seeded, source.clone()).unwrap();
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        window.state.open_document_path(window.hwnd, source);
        super::window_tabs_test::click_table_cell(&window, 0, 0, false);
        let current = || window.state.preview.borrow().current_table_row_break_macro().unwrap();
        let before = current();
        let run = |record: bool, approve: bool| {
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 639 } else { 640 })]);
            steps.push_back(("표 행 나눔 기록 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            run_macro_steps(&window, steps, None, true);
        };
        run(true, false);
        assert_eq!(current(), before);
        assert!(macros.load_recording(id, "여백").unwrap().is_none());
        run(true, true);
        assert!(macros.load_recording(id, "여백").unwrap().is_some());
        assert!(current().0.revision > before.0.revision);
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
        assert_eq!(current().1, before.1);
        run(false, true);
        assert!(macros.load_recording(id, "여백").unwrap().is_some());
        assert!(current().0.revision > before.0.revision);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_png_resize_macro_menu_preserves_picture_and_history() {
    use jueony_editor_native::{PageLength, TextPosition, macro_replay::DocumentMacro};
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    on_test_desktop("PngResizeMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let window = Window::create().unwrap();
        let select = || {
            let bounds = window.state.preview.borrow().page().unwrap().pictures[0].bounds;
            assert!(window.state.preview.borrow_mut().begin_text_drag(
                bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0,
            ).is_some());
        };
        let current = || {
            let preview = window.state.preview.borrow();
            (preview.page_with_version().unwrap().0, preview.picture_resize_for_edit().unwrap().size)
        };
        let run = |record, approved| {
            DRAFT_VALUES.set(Some("3800, 2600".encode_utf16().chain([0]).collect()));
            MASTER_REVIEW.set(None);
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 641 } else { 642 })]);
            if record { steps.push_back(("PNG 크기 기록", IDOK.0 as usize)); }
            steps.push_back(("PNG 크기 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
            run_macro_steps(&window, steps, None, true);
            assert_eq!(MASTER_REVIEW.take(), Some((
                "너비 3000 × 높이 2200 HWPUNIT".into(),
                "너비 3800 × 높이 2600 HWPUNIT".into(),
            )));
        };
        let mut editor = jueony_editor_native::open();
        let fixture = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
        let png = editor.page_layout(fixture, 0..1).unwrap().pages[0].pictures[0].png.clone();
        let before = (PageLength(3000), PageLength(2200));
        let after = (PageLength(3800), PageLength(2600));
        let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            macros.save(workspace, "PNG", "old", "new").unwrap();
            MACRO_INDEX.set(macros.list(workspace).unwrap().iter().position(|entry| entry.name() == "PNG").unwrap());
            let mut legacy = DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            macros.save_recording(workspace, "legacy", &legacy).unwrap();
            let recording = directory.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let saved_before = std::fs::read(&recording).unwrap();

            let blank = editor.create_document().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
            let seeded = editor.insert_inline_png(blank, at, before.0, before.1, &png).unwrap();
            let source = scratch.path().join(format!("png-source.{ext}"));
            editor.save_new_file(seeded, source.clone()).unwrap();
            let source_bytes = std::fs::read(&source).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            select();
            let initial = current();
            run(true, false);
            assert_eq!(current(), initial);
            let blocker = OpenOptions::new().read(true).share_mode(1).open(&recording).unwrap();
            run(true, true);
            assert_eq!(current(), initial);
            assert_eq!(window.state.preview.borrow().notice(), Some("업무 기록을 저장하지 못해 PNG 크기 변경을 취소했습니다."));
            assert_eq!(std::fs::read(&recording).unwrap(), saved_before);
            drop(blocker);
            run(true, true);
            assert_eq!(current().1, after);
            assert_eq!(current().0.revision, initial.0.revision + 1);
            let saved = std::fs::read(&recording).unwrap();

            undo();
            select();
            assert_eq!(current().1, before);
            let restored = current();
            run(false, false);
            assert_eq!(current(), restored);
            run(false, true);
            assert_eq!(current().0.revision, restored.0.revision + 1);
            let output = scratch.path().join(format!("png-result.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            let picture = &editor.page_layout(reopened, 0..1).unwrap().pages[0].pictures[0];
            assert_eq!(editor.inline_png_size(reopened, picture.owner.unwrap()), Ok(after));
            assert_eq!(picture.png, png);
            assert!(editor.encode_document(reopened, format).is_ok());
            undo();
            select();
            assert_eq!(current().1, before);
            assert_eq!(std::fs::read(source).unwrap(), source_bytes);
            assert_eq!(std::fs::read(&recording).unwrap(), saved);
            exercise_png_placement_recording(&window, &macros, workspace, format, ext, scratch.path(), &recording);
        }
    });
}

fn exercise_png_placement_recording(
    window: &Window, macros: &MacroStore, workspace: WorkspaceId, format: DocumentFormat,
    extension: &str, directory: &Path, recording: &Path,
) {
    use std::{fs, os::windows::fs::OpenOptionsExt};

    let name = "떠 있는 PNG";
    macros.save(workspace, name, "old", "new").unwrap();
    let selection = macros.list(workspace).unwrap().iter().position(|entry| entry.name() == name).unwrap();
    let source = directory.join(format!("placement-source.{extension}"));
    let second = directory.join(format!("placement-replay.{extension}"));
    let mut editor = jueony_editor_native::open();
    let fixture = editor.open_document(include_bytes!("../tests/fixtures/floating-behind-text-png.hwpx")).unwrap();
    let original = editor.encode_document(fixture, format).unwrap();
    fs::write(&source, &original).unwrap();
    fs::write(&second, &original).unwrap();
    window.state.open_document_path(window.hwnd, source.clone());
    let picture = || window.state.preview.borrow().page().unwrap().pictures[0].clone();
    let select = || {
        let bounds = picture().bounds;
        assert!(window.state.preview.borrow_mut().begin_text_drag(
            bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0,
        ).is_some());
        assert!(window.state.preview.borrow().picture_placement_for_edit().is_some());
    };
    let current = || window.state.preview.borrow().document_version();
    let run = |answer: Option<bool>| {
        MACRO_INDEX.set(selection);
        MASTER_REVIEW.set(None);
        let mut steps = VecDeque::from([("저장된 반복 치환", 685)]);
        if let Some(approved) = answer {
            steps.push_back(("PNG 배치 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
        }
        run_macro_steps(window, steps, None, true);
    };
    let original_picture = picture();
    assert!(!original_picture.inline);
    let initial = current();
    run(None);
    assert_eq!(current(), initial);
    select();
    run(Some(false));
    assert_eq!(current(), initial);
    let (before, after) = MASTER_REVIEW.take().unwrap();
    assert!(before.contains("떠 있는 PNG") && after.contains("기존 본문 위치에서 글자처럼 배치"));
    assert!(after.contains("업무 기록 저장 이름"));

    let saved_before = fs::read(recording).unwrap();
    let blocked = fs::OpenOptions::new().read(true).share_mode(1).open(recording).unwrap();
    run(Some(true));
    assert_eq!(current(), initial);
    assert_eq!(picture(), original_picture);
    assert_eq!(fs::read(recording).unwrap(), saved_before);
    assert_eq!(window.state.preview.borrow().notice(), Some("업무 기록을 저장하지 못해 PNG 배치 변경을 취소했습니다."));
    drop(blocked);

    let retired = source.with_extension("placement-previous");
    let (stale, previous) = (source.clone(), retired.clone());
    before_macro_review_response(move || {
        fs::rename(&stale, &previous).unwrap();
        fs::copy(&previous, &stale).unwrap();
    });
    run(Some(true));
    assert_eq!(current(), initial);
    assert_eq!(fs::read(recording).unwrap(), saved_before);
    fs::remove_file(&source).unwrap();
    fs::rename(retired, &source).unwrap();

    run(Some(true));
    assert_eq!(current().revision, initial.revision + 1);
    let placed = picture();
    assert!(placed.inline);
    assert_eq!(placed.owner, original_picture.owner);
    assert_eq!(placed.png, original_picture.png);
    assert_eq!((placed.bounds.width, placed.bounds.height), (original_picture.bounds.width, original_picture.bounds.height));
    let persisted = fs::read(recording).unwrap();
    let snapshot: serde_json::Value = serde_json::from_slice(&persisted).unwrap();
    assert_eq!(snapshot["schema"], serde_json::json!(37));
    window.state.preview.borrow_mut().restore_history(false);
    assert_eq!(picture(), original_picture);
    let undone = current();
    window.state.preview.borrow_mut().restore_history(false);
    assert_eq!(current(), undone);

    window.state.open_document_path(window.hwnd, second.clone());
    select();
    let fresh = current();
    run(Some(false));
    assert_eq!(current(), fresh);
    run(Some(true));
    assert_eq!(current().revision, fresh.revision + 1);
    assert_eq!(picture(), placed);
    let output = directory.join(format!("placement-result.{extension}"));
    window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let output = fs::read(output).unwrap();
    let reopened = editor.open_document(&output).unwrap();
    assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].pictures, [placed]);
    let owner = original_picture.owner.unwrap();
    let address = rhwp_wrap::PictureAddress { anchor: rhwp_wrap::BodyParagraph {
        section: owner.anchor.section, paragraph: owner.anchor.index,
    }, control: owner.control };
    let saved_engine = rhwp_wrap::open_document(&output).unwrap();
    assert_eq!(saved_engine.body_picture_anchor(address).unwrap().byte, "앞🙂".len());
    assert_eq!(editor.paragraph(reopened, owner.anchor), Ok("앞🙂뒤"));
    window.state.preview.borrow_mut().restore_history(false);
    assert_eq!(picture(), original_picture);
    assert_eq!(fs::read(source).unwrap(), original);
    assert_eq!(fs::read(second).unwrap(), original);
    assert_eq!(fs::read(recording).unwrap(), persisted);
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_paragraph_style_macro_menu_reviews_and_replays() {
    use jueony_editor_native::macro_replay::DocumentMacro;
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    on_test_desktop("ParagraphStyleMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let window = Window::create().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let version = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;
        let open = |path: &Path| window.state.open_document_path(window.hwnd, path.to_owned());
        let run = |command, approved: Option<bool>| {
            MASTER_REVIEW.set(None);
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if let Some(approved) = approved {
                steps.push_back(("문단 스타일 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
            let review = MASTER_REVIEW.take();
            if approved.is_some() {
                let (before, after) = review.unwrap();
                assert!(before.contains("구역 1 · 문단 1") && before.contains("합성 본문") && before.contains("(ID "));
                assert!(after.contains("스타일 본문 (ID ") && after.contains("합성 본문"));
            } else {
                assert!(review.is_none());
            }
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            macros.save(workspace, "스타일", "old", "new").unwrap();
            let mut legacy = DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            macros.save_recording(workspace, "legacy", &legacy).unwrap();
            let recording = directory.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let initial_recording = std::fs::read(&recording).unwrap();

            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let seeded = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성 본문",
            }).unwrap();
            let source = scratch.path().join(format!("style-source.{ext}"));
            editor.save_new_file(seeded, source.clone()).unwrap();
            let source_bytes = std::fs::read(&source).unwrap();
            let styles = editor.paragraph_style_declarations(seeded).unwrap();
            let after = styles.iter().find(|(_, name)| name == "본문").unwrap().0;

            open(&source);
            let initial = version();
            run(643, Some(false));
            assert_eq!(version(), initial);
            assert_eq!(std::fs::read(&recording).unwrap(), initial_recording);
            let blocker = OpenOptions::new().read(true).share_mode(1).open(&recording).unwrap();
            run(643, Some(true));
            assert_eq!(version(), initial);
            assert_eq!(window.state.preview.borrow().notice(), Some("업무 기록을 저장하지 못해 문단 스타일 변경을 취소했습니다."));
            assert_eq!(std::fs::read(&recording).unwrap(), initial_recording);
            drop(blocker);
            run(643, Some(true));
            assert_eq!(version().revision, initial.revision + 1);
            let bytes = std::fs::read(&recording).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["schema"], 11);

            let wrong = scratch.path().join(format!("style-wrong.{ext}"));
            let altered = editor.replace_text(ReplaceText {
                version: seeded, range: TextRange { paragraph, bytes: 0.."합성 본문".len() }, replacement: "바뀐 문단",
            }).unwrap();
            editor.save_new_file(altered, wrong.clone()).unwrap();
            open(&wrong);
            let stale = version();
            run(644, None);
            assert_eq!(version(), stale);

            open(&source);
            let before = version();
            run(644, Some(false));
            assert_eq!(version(), before);
            run(644, Some(true));
            assert_eq!(version().revision, before.revision + 1);
            let output = scratch.path().join(format!("style-result.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(after));
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("합성 본문"));
            assert!(editor.encode_document(reopened, format).is_ok());
            let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
            undo();
            let undone = version();
            assert_eq!(undone.revision, before.revision + 2);
            undo();
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), source_bytes);
            assert_eq!(std::fs::read(recording).unwrap(), bytes);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_heading_repeat_macro_menu_preserves_table_and_history() {
    use jueony_editor_native::{TablePagination, TablePageBreak, TextPosition, macro_replay::DocumentMacro};
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};

    on_test_desktop("HeadingRepeatMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        let paragraph = Paragraph { section: 0, index: 0 };
        let open = |path: &Path| window.state.open_document_path(window.hwnd, path.to_owned());
        let select = |column| super::window_tabs_test::click_table_cell(&window, 0, column, false);
        let version = || window.state.preview.borrow().page_with_version().unwrap().0;
        let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
        let run = |command, approval: Option<bool>| {
            MASTER_REVIEW.set(None);
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if let Some(approve) = approval {
                steps.push_back(("제목 행 반복 기록 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
            let review = MASTER_REVIEW.take();
            if approval.is_some() {
                let (before, after) = review.unwrap();
                assert!(before.contains(" · 셀 1행 1열") && before.contains("제목 행 1개 · 반복 꺼짐"));
                assert!(after.contains("제목 행 1개 · 반복 켜짐"));
            } else {
                assert!(review.is_none());
            }
        };
        let before = TablePagination { page_break: TablePageBreak::Row, header_rows: 1, repeat_header: false };
        let after = TablePagination { repeat_header: true, ..before };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            macros.save(workspace, "제목 행", "old", "new").unwrap();
            let mut legacy = DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            macros.save_recording(workspace, "legacy", &legacy).unwrap();
            let records = directory.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let previous = std::fs::read(&records).unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let inserted = editor.insert_table(blank, TextPosition { paragraph, byte: 0 }, 3, 2).unwrap();
            let table = editor.tables(inserted, paragraph).unwrap()[0];
            let seeded = editor.set_table_pagination(inserted, table, before).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            editor.save_new_file(seeded, source.clone()).unwrap();
            let original = std::fs::read(&source).unwrap();
            let changed = editor.set_table_pagination(seeded, table, TablePagination { header_rows: 2, ..before }).unwrap();
            let wrong = scratch.path().join(format!("changed.{ext}"));
            editor.save_new_file(changed, wrong.clone()).unwrap();

            open(&source);
            select(0);
            let initial = version();
            run(645, Some(false));
            assert_eq!(version(), initial);
            let blocker = OpenOptions::new().read(true).share_mode(1).open(&records).unwrap();
            run(645, Some(true));
            assert_eq!(version(), initial);
            assert_eq!(std::fs::read(&records).unwrap(), previous);
            assert_eq!(window.state.preview.borrow().notice(), Some("업무 기록을 저장하지 못해 제목 행 반복 변경을 취소했습니다."));
            drop(blocker);

            let source_tab = window.state.active_document_tab();
            let twin = scratch.path().join(format!("twin.{ext}"));
            std::fs::write(&twin, &original).unwrap();
            assert!(window.state.create_document_tab(window.hwnd, Some(twin.clone())));
            let twin_tab = window.state.active_document_tab();
            assert_ne!(source_tab, twin_tab);
            window.state.change_tab_during_test_prompt(window.hwnd);
            assert_eq!(window.state.active_document_tab(), source_tab);
            select(0);
            let target = window.state.preview.borrow().current_table_row_break_macro().unwrap();
            assert_eq!(target.0, initial);
            let owner = window.hwnd;
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                state.change_tab_during_test_prompt(owner);
                assert_eq!(state.active_document_tab(), twin_tab);
                state.change_tab_during_test_prompt(owner);
                assert_eq!(state.active_document_tab(), source_tab);
                assert_eq!(state.preview.borrow().current_table_row_break_macro().unwrap(), target);
            })));
            run(645, Some(true));
            assert_eq!(version(), initial, "approval after a tab round trip must be rejected");
            assert_eq!(std::fs::read(&records).unwrap(), previous);
            assert_eq!(std::fs::read(&twin).unwrap(), original);
            window.state.change_tab_during_test_prompt(window.hwnd);
            window.state.close_active_tab(window.hwnd);
            assert_eq!(window.state.active_document_tab(), source_tab);
            select(0);

            run(645, Some(true));
            assert_eq!(version().revision, initial.revision + 1);
            let saved = std::fs::read(&records).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&saved).unwrap()["schema"], 12);
            undo();
            let undone = version();
            undo();
            assert_eq!(version(), undone);

            open(&wrong);
            select(0);
            let stale = version();
            run(646, None);
            assert_eq!(version(), stale);
            open(&source);
            select(1);
            let wrong_cell = version();
            run(646, None);
            assert_eq!(version(), wrong_cell);
            select(0);
            run(646, Some(false));
            assert_eq!(version(), wrong_cell);
            run(646, Some(true));
            assert_eq!(version().revision, wrong_cell.revision + 1);
            let output = scratch.path().join(format!("result.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.table_pagination(reopened, table), Ok(after));
            assert!(editor.encode_document(reopened, format).is_ok());
            undo();
            let restored = version();
            undo();
            assert_eq!(version(), restored);
            assert_eq!(std::fs::read(source).unwrap(), original);
            assert_eq!(std::fs::read(records).unwrap(), saved);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_tab_adjacent_single_delete_keeps_tab_and_character_format() {
    use crate::selection::Direction;
    use jueony_editor_native::TextPosition;
    use jueony_editor_native::{CharacterFormat, FontSlant, FontWeight, FormatBodyText};
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    on_test_desktop("TabAdjacentBodyRecording", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let window = Window::create().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let open = |path: &Path| window.state.open_document_path(window.hwnd, path.to_owned());
        let select = |needle| {
            let mut preview = window.state.preview.borrow_mut();
            let byte = if needle == "x" { 1 } else { 3 };
            preview.return_from_story(TextPosition { paragraph, byte });
            preview.move_horizontal(Direction::Right, true);
        };
        let current = || {
            let preview = window.state.preview.borrow();
            let snapshot = preview.paragraph_snapshot().unwrap();
            (snapshot.version, snapshot.text.to_owned())
        };
        let run = |command, approval: Option<bool>| {
            DRAFT_VALUES.set(Some(vec![0]));
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if command == 628 {
                steps.push_back(("본문 반복 치환", IDOK.0 as usize));
            }
            if let Some(approve) = approval {
                steps.push_back(("본문 선택 치환 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let seed = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "LxTABMARKyR",
        }).unwrap();
        let style = CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) };
        let styled = editor.set_body_character_format(FormatBodyText {
            version: seed, range: TextRange { paragraph, bytes: 0..1 }, format: style,
        }).unwrap();
        let styled = editor.set_body_character_format(FormatBodyText {
            version: styled, range: TextRange { paragraph, bytes: 10..11 }, format: style,
        }).unwrap();
        let mut input = ZipArchive::new(Cursor::new(editor.encode_document(styled, DocumentFormat::Hwpx).unwrap())).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                assert_eq!(xml.matches("TABMARK").count(), 1);
                output.write_all(xml.replace("TABMARK", r#"<hp:tab width="0" leader="0" type="1"/>"#).as_bytes()).unwrap();
            } else {
                std::io::copy(&mut entry, &mut output).unwrap();
            }
        }
        let template = output.finish().unwrap().into_inner();
        let valid = editor.open_document(&template).unwrap();
        assert_eq!(editor.paragraph(valid, paragraph), Ok("Lx\tyR"));
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (needle, expected) in [("x", "L\tyR"), ("y", "Lx\tR")] {
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &format!("{ext}-{needle}") },
                ).unwrap() else { panic!("workspace creation") };
                macros.save(workspace, "삭제", needle, "").unwrap();
                let source = scratch.path().join(format!("source-{needle}.{ext}"));
                let original = editor.encode_document(valid, format).unwrap();
                std::fs::write(&source, &original).unwrap();
                let original_document = editor.open_document(&original).unwrap();
                let tabs = editor.paragraph_tabs(original_document, paragraph);
                open(&source);
                select(needle);
                let before = current();
                run(628, Some(false));
                assert_eq!(current(), before);
                assert!(macros.load_recording(workspace, "삭제").unwrap().is_none());
                run(628, Some(true));
                assert_eq!(current().1, expected);
                let record = macros.load_recording(workspace, "삭제").unwrap().unwrap();

                let changed = editor.replace_text(ReplaceText {
                    version: original_document, range: TextRange { paragraph, bytes: 0..1 }, replacement: "N",
                }).unwrap();
                let wrong = scratch.path().join(format!("wrong-{needle}.{ext}"));
                editor.save_new_file(changed, wrong.clone()).unwrap();
                open(&wrong);
                select(needle);
                let stale = current();
                run(629, None);
                assert_eq!(current(), stale);
                open(&source);
                select(needle);
                let initial = current();
                run(629, Some(true));
                assert_eq!(current().0.revision, initial.0.revision + 1);
                assert_eq!(current().1, expected);
                let path = scratch.path().join(format!("result-{needle}.{ext}"));
                window.state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let reopened = editor.open_file(path).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok(expected));
                assert_eq!(editor.paragraph_tabs(reopened, paragraph), tabs);
                let pages = editor.page_layout(reopened, 0..1).unwrap();
                for marker in ['L', 'R'] {
                    let run = pages.pages[0].text.iter().find(|run| run.text.contains(marker)).unwrap();
                    assert_eq!((run.font_weight, run.font_slant), (FontWeight::Bold, FontSlant::Italic));
                }
                let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
                undo();
                assert_eq!(current().1, "Lx\tyR");
                let undone = current();
                undo();
                assert_eq!(current(), undone);
                assert_eq!(std::fs::read(source).unwrap(), original);
                assert_eq!(macros.load_recording(workspace, "삭제").unwrap(), Some(record));
            }
            for (byte, expected) in [(2, "LxQ\tyR"), (3, "Lx\tQyR")] {
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &format!("{ext}-input-{byte}") },
                ).unwrap() else { panic!("workspace creation") };
                macros.save(workspace, "입력", "x", "Q").unwrap();
                let source = scratch.path().join(format!("input-{byte}.{ext}"));
                let original = editor.encode_document(valid, format).unwrap();
                std::fs::write(&source, &original).unwrap();
                open(&source);
                let at = TextPosition { paragraph, byte };
                window.state.preview.borrow_mut().return_from_story(at);
                let before = current();
                run(628, Some(false));
                assert_eq!(current(), before);
                assert!(macros.load_recording(workspace, "입력").unwrap().is_none());

                unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM('Q' as usize)), Some(LPARAM(1))); }
                assert_eq!(current().1, expected);
                assert_eq!(current().0.revision, before.0.revision + 1);
                let output = scratch.path().join(format!("input-result-{byte}.{ext}"));
                window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok(expected));
                let pages = editor.page_layout(reopened, 0..1).unwrap();
                for marker in ['L', 'R'] {
                    let run = pages.pages[0].text.iter().find(|run| run.text.contains(marker)).unwrap();
                    assert_eq!((run.font_weight, run.font_slant), (FontWeight::Bold, FontSlant::Italic));
                }
                let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
                undo();
                assert_eq!(current().1, "Lx\tyR");
                let undone = current();
                undo();
                assert_eq!(current(), undone);

                window.state.preview.borrow_mut().return_from_story(at);
                run(628, Some(true));
                assert_eq!(current().1, expected);
                open(&source);
                let staged = editor.open_document(&original).unwrap();
                let mut recipe = jueony_editor_native::macro_replay::DocumentMacro::default();
                recipe.record_replace(&mut editor, ReplaceText {
                    version: staged, range: TextRange { paragraph, bytes: byte..byte }, replacement: "Q",
                }).unwrap();
                macros.save_recording(workspace, "입력", &recipe).unwrap();
                let stored = macros.load_recording(workspace, "입력").unwrap().unwrap();
                assert_eq!(stored, recipe);
                let replayed = stored.replay(&original, format, &std::collections::BTreeMap::new()).unwrap();
                let replayed = editor.open_document(&replayed).unwrap();
                assert_eq!(editor.paragraph(replayed, paragraph), Ok(expected));
                let fresh = editor.open_document(&original).unwrap();
                let changed = editor.replace_text(ReplaceText {
                    version: fresh, range: TextRange { paragraph, bytes: 0..1 }, replacement: "N",
                }).unwrap();
                let altered = editor.encode_document(changed, format).unwrap();
                assert_eq!(stored.replay(&altered, format, &std::collections::BTreeMap::new()),
                    Err(jueony_editor_native::macro_replay::ReplayError::ChangedText));
                open(&source);
                window.state.preview.borrow_mut().return_from_story(at);
                let playback = current();
                run(629, Some(false));
                assert_eq!(current(), playback);
                run(629, Some(true));
                assert_eq!(current().1, expected);
                assert_eq!(current().0.revision, playback.0.revision + 1);
                let result = scratch.path().join(format!("replayed-{byte}.{ext}"));
                window.state.preview.borrow_mut().save_new_file(result.clone()).unwrap();
                let reopened = editor.open_file(result).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok(expected));
                for marker in ['L', 'R'] {
                    let layout = editor.page_layout(reopened, 0..1).unwrap();
                    let run = layout.pages[0].text.iter().find(|run| run.text.contains(marker)).unwrap();
                    assert_eq!((run.font_weight, run.font_slant), (FontWeight::Bold, FontSlant::Italic));
                }
                undo();
                assert_eq!(current().1, "Lx\tyR");
                assert_eq!(std::fs::read(source).unwrap(), original);
                assert_eq!(macros.load_recording(workspace, "입력").unwrap(), Some(recipe));
            }
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_final_two_line_macro_library_records_atomically() {
    use jueony_editor_native::macro_store::final_two_line::{
        FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording,
    };
    use std::{fs, os::windows::fs::OpenOptionsExt};

    on_test_desktop("FinalTwoLineMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let window = Window::create().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let scratch_version = editor.create_document().unwrap();
        let seeded = editor.replace_text(ReplaceText {
            version: scratch_version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "기존🙂",
        }).unwrap();
        let version = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;
        let open = |source: &Path| {
            window.state.open_document_path(window.hwnd, source.to_owned());
            window.state.preview.borrow_mut().return_from_story(TextPosition { paragraph, byte: "기존🙂".len() });
        };
        let run = |approved| {
            TWO_LINE_INPUT.set(true);
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 647),
                ("마지막 본문 문단에 두 줄 삽입", IDOK.0 as usize),
                ("두 줄 삽입 및 업무 기록 승인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize),
            ]), None, true);
            TWO_LINE_INPUT.set(false);
            let (before, after) = MASTER_REVIEW.take().unwrap();
            assert!(before.contains("업무: ") && before.contains("두 줄 합성 기록") && before.contains("기존🙂"));
            assert!(after.contains("첫🚀") && after.contains("둘째"));
        };

        for (ext, format, recorded) in [
            ("hwp", DocumentFormat::Hwp, FinalTwoLineFormat::Hwp),
            ("hwpx", DocumentFormat::Hwpx, FinalTwoLineFormat::Hwpx),
        ] {
            let WorkspaceChange::WorkspaceCreated(workspace) =
                workspaces.apply(WorkspaceCommand::CreateWorkspace { name: ext }).unwrap()
                else { panic!("workspace creation") };
            macros.save_final_two_line_recording(workspace, "fixture", &FinalTwoLineRecording {
                format: recorded, source: "fixture".into(), lines: ["a".into(), "b".into()],
                local_style: "본문".into(), english_style: "Body".into(), direction: FinalTwoLineDirection::Default, resolved_format: None,
            }).unwrap();
            let sidecar = directory.join(format!("macro-definitions-{}.final-two-line-recordings.json", workspace.get()));
            let old = fs::read(&sidecar).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(seeded, format).unwrap();
            fs::write(&source, &bytes).unwrap();
            open(&source);
            let before = version();
            run(false);
            assert_eq!(version(), before);
            let blocker = fs::OpenOptions::new().read(true).share_mode(3).open(&sidecar).unwrap();
            run(true);
            assert_eq!(version(), before);
            assert_eq!(fs::read(&sidecar).unwrap(), old);
            drop(blocker);

            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true);
            assert_eq!(version(), before);
            assert_eq!(fs::read(&sidecar).unwrap(), old);
            assert_eq!(fs::read(&source).unwrap(), bytes);
            fs::remove_file(&source).unwrap();
            fs::rename(source.with_extension("original"), &source).unwrap();

            run(true);
            assert_eq!(version().revision, before.revision + 1);
            let recipe = MacroStore::open(&directory).unwrap()
                .load_final_two_line_recording(workspace, "두 줄 합성 기록").unwrap().unwrap();
            assert_eq!(recipe.lines, [" 첫🚀", "둘째"]);
            assert!(recipe.resolved_format.is_some());
            let output = scratch.path().join(format!("saved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let revision = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph(revision, paragraph), Ok("기존🙂 첫🚀"));
            assert_eq!(editor.paragraph(revision, Paragraph { index: 1, ..paragraph }), Ok("둘째"));
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, "기존🙂");
            let recorded_bytes = fs::read(&sidecar).unwrap();
            let replay = |approved: Option<bool>| {
                let mut steps = VecDeque::from([("저장된 반복 치환", 648)]);
                if let Some(approved) = approved {
                    steps.push_back(("두 줄 삽입 및 업무 기록 승인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
                }
                run_macro_steps(&window, steps, None, true);
            };

            open(&source);
            let replay_before = version();
            MACRO_INDEX.set(0);
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 648), ("저장된 반복 치환", IDCANCEL.0 as usize),
            ]), None, true);
            assert_eq!(version(), replay_before);
            MACRO_INDEX.set(1);
            replay(Some(false));
            assert_eq!(version(), replay_before);
            CHANGE_TWO_LINE_RECORD.set(Some(sidecar.clone()));
            replay(Some(true));
            assert_eq!(version(), replay_before);
            assert_eq!(fs::read(&sidecar).unwrap(), b"{broken");
            fs::write(&sidecar, &recorded_bytes).unwrap();

            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            replay(Some(true));
            assert_eq!(version(), replay_before);
            fs::remove_file(&source).unwrap();
            fs::rename(source.with_extension("original"), &source).unwrap();

            let style_fixture = editor.open_document(&bytes).unwrap();
            let bold = editor.set_body_character_format(jueony_editor_native::FormatBodyText {
                version: style_fixture, range: TextRange { paragraph, bytes: 0.."기존🙂".len() },
                format: jueony_editor_native::CharacterFormat {
                    weight: Some(jueony_editor_native::FontWeight::Bold), slant: None,
                },
            }).unwrap();
            let styled = scratch.path().join(format!("styled.{ext}"));
            fs::write(&styled, editor.encode_document(bold, format).unwrap()).unwrap();
            open(&styled);
            let styled_before = version();
            replay(None);
            assert_eq!(version(), styled_before);

            open(&source);
            let replay_before = version();
            replay(Some(true));
            assert_eq!(version().revision, replay_before.revision + 1);
            let output = scratch.path().join(format!("replayed.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("기존🙂 첫🚀"));
            assert_eq!(editor.paragraph(reopened, Paragraph { index: 1, ..paragraph }), Ok("둘째"));
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, "기존🙂");
            assert_eq!(fs::read(&sidecar).unwrap(), recorded_bytes);
            MACRO_INDEX.set(0);
            assert_eq!(fs::read(&source).unwrap(), bytes);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_final_two_line_json_exchange_uses_review_and_protects_files() {
    use crate::file_dialog::VIEW_BACKUP_REQUEST;
    use jueony_editor_native::macro_store::final_two_line::{
        FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording,
    };
    use std::fs;

    on_test_desktop("TwoLineExchange", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "교환 업무" },
        ).unwrap() else { panic!("workspace") };
        let local = MacroStore::open(&directory).unwrap();
        let external_dir = scratch.path().join("sender");
        fs::create_dir(&external_dir).unwrap();
        let external = MacroStore::open(&external_dir).unwrap();
        let window = Window::create().unwrap();

        let drive = |command, index, path: &Path, cancel, approval: Option<bool>| {
            MACRO_INDEX.set(index);
            VIEW_BACKUP_REQUEST.set(Some((path.to_owned(), cancel)));
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if let Some(approved) = approval {
                steps.push_back(("두 줄 기록 가져오기 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };
        for (index, format) in [FinalTwoLineFormat::Hwp, FinalTwoLineFormat::Hwpx].into_iter().enumerate() {
            let recipe = FinalTwoLineRecording {
                format, source: "원문🙂".into(), lines: ["첫 줄".into(), "둘째 줄".into()],
                local_style: "본문".into(), english_style: "Body".into(),
                direction: FinalTwoLineDirection::Ltr, resolved_format: Some([42; 32]),
            };
            let name = format!("export-{index}");
            local.save_final_two_line_recording(workspace, &name, &recipe).unwrap();
            let output = scratch.path().join(format!("output-{index}.json"));
            let selected = local.list_final_two_line_recordings(workspace).unwrap().iter()
                .position(|(recording_name, _)| recording_name == &name).unwrap();
            drive(649, selected, &output, true, None);
            assert!(!output.exists());
            drive(649, selected, &output, false, None);
            let exported = fs::read(&output).unwrap();
            assert_eq!(MacroStore::preview_final_two_line_import(&output, workspace).unwrap().recipe(), &recipe);
            fs::write(&output, b"existing bytes").unwrap();
            drive(649, selected, &output, false, None);
            assert_eq!(fs::read(&output).unwrap(), b"existing bytes");
            fs::write(&output, &exported).unwrap();

            let incoming = format!("import-{index}");
            external.save_final_two_line_recording(workspace, &incoming, &recipe).unwrap();
            let source = scratch.path().join(format!("input-{index}.json"));
            external.export_final_two_line_recording(workspace, &incoming, &recipe, &source).unwrap();
            let original = fs::read(&source).unwrap();
            drive(650, 0, &source, false, Some(false));
            assert!(local.load_final_two_line_recording(workspace, &incoming).unwrap().is_none());
            let mut changed: serde_json::Value = serde_json::from_slice(&original).unwrap();
            changed["recording"]["recipe"]["lines"][1] = serde_json::json!("다른 줄");
            let changed = serde_json::to_vec(&changed).unwrap();
            REPLACE_EXCHANGE.set(Some((source.clone(), changed.clone())));
            drive(650, 0, &source, false, Some(true));
            assert!(local.load_final_two_line_recording(workspace, &incoming).unwrap().is_none());
            assert_eq!(fs::read(&source).unwrap(), changed);
            fs::write(&source, &original).unwrap();

            drive(650, 0, &source, false, Some(true));
            assert_eq!(local.load_final_two_line_recording(workspace, &incoming).unwrap(), Some(recipe));
            let before = fs::read(directory.join(format!("macro-definitions-{}.final-two-line-recordings.json", workspace.get()))).unwrap();
            drive(650, 0, &source, false, Some(true));
            assert_eq!(fs::read(directory.join(format!("macro-definitions-{}.final-two-line-recordings.json", workspace.get()))).unwrap(), before);
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(fs::read(&output).unwrap(), exported);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_rectangle_axis_macro_records_and_replays_both_formats() {
    exercise_rectangle_macro(false);
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_rectangle_size_macro_records_and_replays_both_formats() {
    exercise_rectangle_macro(true);
}

fn exercise_rectangle_macro(both: bool) {
    use jueony_editor_native::PageLength;
    use std::{fs, os::windows::fs::OpenOptionsExt};
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};

    fn exercise(both: bool) {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let window = Window::create().unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle.hwpx")).unwrap();
        let version = || window.state.preview.borrow().page_with_version().unwrap().0;
        let select = || {
            let mut preview = window.state.preview.borrow_mut();
            let rectangle = preview.page_with_version().unwrap().1.basic_rectangle.unwrap();
            let bounds = rectangle.bounds;
            preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            assert_eq!(preview.selected_rectangle().map(|(shape, _)| shape), Some(rectangle));
            rectangle
        };
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let WorkspaceChange::WorkspaceCreated(workspace) =
                workspaces.apply(WorkspaceCommand::CreateWorkspace { name: ext }).unwrap()
                else { panic!("workspace creation") };
            macros.save(workspace, "사각형 한 축", "old", "new").unwrap();
            let mut legacy = jueony_editor_native::macro_replay::DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            macros.save_recording(workspace, "fixture", &legacy).unwrap();
            let sidecar = directory.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let original_records = fs::read(&sidecar).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let original = select();
            let before = version();
            let (width, height) = window.state.preview.borrow().rectangle_selection(original).unwrap().size();
            let (next_width, next_height) = if both { (width.0 + 300, height.0 + 300) }
                else if format == DocumentFormat::Hwp { (width.0 + 300, height.0) }
                else { (width.0, height.0 + 300) };
            let run = |record, approved| {
                MACRO_INDEX.set(0);
                let mut steps = VecDeque::from([("저장된 반복 치환", if record { 651 } else { 652 })]);
                if record {
                    DRAFT_VALUES.set(Some(format!("{next_width}, {next_height}").encode_utf16().chain([0]).collect()));
                    steps.push_back(("사각형 크기 기록", IDOK.0 as usize));
                }
                steps.push_back((if both { "사각형 두 축 변경 확인" } else { "사각형 한 축 변경 확인" }, if approved { IDOK.0 } else { IDCANCEL.0 } as usize));
                run_macro_steps(&window, steps, None, true);
                DRAFT_VALUES.set(None);
                let (before, after) = MASTER_REVIEW.take().unwrap();
                assert!(before.contains("사각형 한 축") && before.contains("HWPUNIT"));
                assert!(after.contains(&(if format == DocumentFormat::Hwp { next_width } else { next_height }).to_string()));
            };

            run(true, false);
            assert_eq!(version(), before);
            let blocker = fs::OpenOptions::new().read(true).share_mode(3).open(&sidecar).unwrap();
            run(true, true);
            assert_eq!(version(), before);
            assert_eq!(fs::read(&sidecar).unwrap(), original_records);
            drop(blocker);
            run(true, true);
            assert_eq!(version().revision, before.revision + 1);
            assert!(macros.load_recording(workspace, "사각형 한 축").unwrap().is_some());
            let stored = fs::read(&sidecar).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&stored).unwrap()["schema"], if both { 29 } else { 13 });
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(select(), original);
            let undone = version();
            run(false, false);
            assert_eq!(version(), undone);
            run(false, true);
            assert_eq!(version().revision, undone.revision + 1);

            let output = scratch.path().join(format!("replayed.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.rectangle_selection(reopened, 0, original.owner).unwrap().size(),
                (PageLength(next_width), PageLength(next_height)));
            let updated = editor.page_layout(reopened, 0..1).unwrap().pages[0].basic_rectangle.unwrap();
            assert_eq!((updated.owner, updated.bounds.x, updated.bounds.y, updated.fill, updated.stroke),
                (original.owner, original.bounds.x, original.bounds.y, original.fill, original.stroke));
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(select(), original);
            let undone = version();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(version(), undone);
            assert_eq!(fs::read(&source).unwrap(), bytes);
            assert_eq!(fs::read(&sidecar).unwrap(), stored);
        }
    }
    if both {
        on_test_desktop("RectangleSizeMacro", |_| exercise(true));
    } else {
        on_test_desktop("RectangleAxisMacro", |_| exercise(false));
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_simple_row_macro_records_replays_and_undoes() {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    on_test_desktop("SimpleRowMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(&profiles).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "표 빈 행 합성" }).unwrap()
            else { panic!("workspace creation") };
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            macros.save(workspace, ext, "old", "new").unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let choose = || super::window_tabs_test::click_table_cell(&window, 0, 0, false);
            choose();
            let version = || window.state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            let run = |record, approved| {
                MACRO_INDEX.set(usize::from(ext == "hwpx"));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", if record { 653 } else { 654 }),
                    ("표 빈 행 삽입 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize),
                ]), None, true);
                let (_, after) = MASTER_REVIEW.take().unwrap();
                assert!(after.contains("2행 위치"));
            };
            run(true, false);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            run(true, true);
            assert_eq!(version().revision, before.revision + 1);
            assert!(macros.load_recording(workspace, ext).unwrap().is_some());
            window.state.preview.borrow_mut().restore_history(false);
            choose();
            let replay = version();
            run(false, false);
            assert_eq!(version(), replay);
            run(false, true);
            assert_eq!(version().revision, replay.revision + 1);
            window.state.preview.borrow_mut().restore_history(false);
            let undone = version();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_simple_column_macro_records_replays_and_undoes() {
    exercise_simple_column_macro(false);
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_left_column_macro_records_replays_and_undoes() {
    exercise_simple_column_macro(true);
}

fn exercise_simple_column_macro(left: bool) {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    fn exercise(left: bool) {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(&profiles).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "표 빈 열 합성" }).unwrap()
            else { panic!("workspace creation") };
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
        let blank = editor.create_document().unwrap();
        let hwp_seed = editor.insert_table_with_width(blank, jueony_editor_native::TextPosition {
            paragraph: Paragraph { section: 0, index: 0 }, byte: 0,
        }, 2, 2, jueony_editor_native::PageLength(18000)).unwrap().version;
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            macros.save(workspace, ext, "old", "new").unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(if ext == "hwp" { hwp_seed } else { seed }, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let choose = || super::window_tabs_test::click_table_cell(&window, 0, 0, false);
            choose();
            let version = || window.state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            let run = |record, approved| {
                MACRO_INDEX.set(usize::from(ext == "hwpx"));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", if record && left { 672 } else if record { 660 } else { 661 }),
                    ("표 빈 열 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize),
                ]), None, true);
                let (_, after) = MASTER_REVIEW.take().unwrap();
                assert!(after.contains(if left { "1열 위치에 빈 열 왼쪽 삽입" } else { "2열 위치" }));
            };
            run(true, false);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true, true);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();
            run(true, true);
            assert_eq!(version().revision, before.revision + 1);
            let recorded = macros.load_recording(workspace, ext).unwrap().unwrap();
            if !left {
                let exchange = scratch.path().join(format!("recorded-{ext}.json"));
                MACRO_INDEX.set(usize::from(ext == "hwpx"));
                VIEW_BACKUP_REQUEST.set(Some((exchange.clone(), false)));
                run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 656)]), None, true);
                assert!(VIEW_BACKUP_REQUEST.take().is_none());
                let reviewed = MacroStore::preview_manual_import(&exchange, workspace).unwrap();
                assert_eq!(reviewed.label(), "표 오른쪽에 빈 열 삽입");

                let definition = macros.list(workspace).unwrap().into_iter()
                    .find(|definition| definition.name() == ext).unwrap();
                let removal = macros.review_recording_removal(&definition).unwrap().unwrap();
                macros.remove_reviewed_recording(removal).unwrap();
                assert!(macros.load_recording(workspace, ext).unwrap().is_none());
                VIEW_BACKUP_REQUEST.set(Some((exchange, false)));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 657),
                    ("반복 작업 기록 가져오기 확인", IDOK.0 as usize),
                ]), None, true);
                assert!(VIEW_BACKUP_REQUEST.take().is_none());
                assert_eq!(macros.load_recording(workspace, ext).unwrap().as_ref(), Some(&recorded));
            }
            window.state.preview.borrow_mut().restore_history(false);
            choose();
            if left {
                let snapshot = || window.state.preview.borrow().serialize_for_page_approval_test(format);
                let selected_cell = || window.state.preview.borrow().current_table_row_break_macro().unwrap().1;
                let record_path = directory.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
                let recorded_bytes = std::fs::read(&record_path).unwrap();
                let before_replay = version();
                let before_bytes = snapshot();
                let before_cell = selected_cell();

                // Replace the file after review opens, keeping its contents identical.
                REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
                run(false, true);
                assert_eq!(version(), before_replay);
                assert_eq!(snapshot(), before_bytes);
                assert_eq!(selected_cell(), before_cell);
                assert_eq!(std::fs::read(&record_path).unwrap(), recorded_bytes);
                let moved = source.with_extension("original");
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                assert_eq!(std::fs::read(&moved).unwrap(), bytes);
                std::fs::remove_file(&source).unwrap();
                std::fs::rename(moved, &source).unwrap();

                window.state.preview.borrow_mut().restore_history(true);
                assert_ne!(snapshot(), before_bytes);
                window.state.preview.borrow_mut().restore_history(false);
                assert_eq!(snapshot(), before_bytes);
                choose();
            }
            let replay = version();
            run(false, false);
            assert_eq!(version(), replay);
            run(false, true);
            assert_eq!(version().revision, replay.revision + 1);
            let target = scratch.path().join(format!("approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(target.clone()).unwrap();
            let saved = editor.open_file(target).unwrap();
            let page = editor.page_layout(saved, 0..1).unwrap();
            assert!(page.pages[0].table_cells.iter().any(|cell| cell.column == 2));
            window.state.preview.borrow_mut().restore_history(false);
            let undone = version();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    }
    if left {
        on_test_desktop("LeftColumnMacro", |_| exercise(true));
    } else {
        on_test_desktop("SimpleColumnMacro", |_| exercise(false));
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_empty_column_delete_macro_records_replays_and_undoes() {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    on_test_desktop("EmptyColumnDeleteMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(&profiles).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "빈 열 삭제 합성" }).unwrap()
            else { panic!("workspace creation") };
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let hwp_seed = editor.insert_table_with_width(blank, jueony_editor_native::TextPosition {
            paragraph: Paragraph { section: 0, index: 0 }, byte: 0,
        }, 2, 2, jueony_editor_native::PageLength(18000)).unwrap().version;
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            macros.save(workspace, ext, "old", "new").unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(hwp_seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let choose = || super::window_tabs_test::click_table_cell(&window, 0, 0, false);
            choose();
            let version = || window.state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            let run = |record, approved| {
                MACRO_INDEX.set(usize::from(ext == "hwpx"));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", if record { 662 } else { 663 }),
                    ("표 빈 열 기록 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize),
                ]), None, true);
                let (_, after) = MASTER_REVIEW.take().unwrap();
                assert!(after.contains("1열 위치"));
            };
            run(true, false);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true, true);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();
            let gate = directory.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            use std::os::windows::fs::OpenOptionsExt;
            let locked = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
            run(true, true);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            drop(locked);
            run(true, true);
            assert_eq!(version().revision, before.revision + 1);
            assert!(macros.load_recording(workspace, ext).unwrap().is_some());
            window.state.preview.borrow_mut().restore_history(false);
            choose();
            let replay = version();
            run(false, false);
            assert_eq!(version(), replay);
            run(false, true);
            assert_eq!(version().revision, replay.revision + 1);
            let target = scratch.path().join(format!("approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(target.clone()).unwrap();
            let saved = editor.open_file(target).unwrap();
            let page = editor.page_layout(saved, 0..1).unwrap();
            assert!(page.pages[0].table_cells.iter().all(|cell| cell.column == 0));
            window.state.preview.borrow_mut().restore_history(false);
            let undone = version();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_empty_row_delete_macro_records_replays_and_undoes() {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    on_test_desktop("EmptyRowDeleteMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = WorkspaceStore::open(&profiles).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "빈 행 삭제 합성" }).unwrap()
            else { panic!("workspace creation") };
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let macros = MacroStore::open(&directory).unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let hwp_seed = editor.insert_table_with_width(blank, jueony_editor_native::TextPosition {
            paragraph: Paragraph { section: 0, index: 0 }, byte: 0,
        }, 2, 2, jueony_editor_native::PageLength(18000)).unwrap().version;
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            macros.save(workspace, ext, "old", "new").unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let bytes = editor.encode_document(hwp_seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let choose = || super::window_tabs_test::click_table_cell(&window, 0, 0, false);
            choose();
            let version = || window.state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            let run = |record, approved| {
                MACRO_INDEX.set(usize::from(ext == "hwpx"));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", if record { 664 } else { 665 }),
                    ("표 빈 행 삭제 확인", if approved { IDOK.0 } else { IDCANCEL.0 } as usize),
                ]), None, true);
                let (_, after) = MASTER_REVIEW.take().unwrap();
                assert!(after.contains("1행 위치"));
            };
            run(true, false);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true, true);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();
            let gate = directory.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            use std::os::windows::fs::OpenOptionsExt;
            let locked = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
            run(true, true);
            assert_eq!(version(), before);
            assert!(macros.load_recording(workspace, ext).unwrap().is_none());
            drop(locked);
            run(true, true);
            assert_eq!(version().revision, before.revision + 1);
            assert!(macros.load_recording(workspace, ext).unwrap().is_some());
            window.state.preview.borrow_mut().restore_history(false);
            choose();
            let replay = version();
            run(false, false);
            assert_eq!(version(), replay);
            run(false, true);
            assert_eq!(version().revision, replay.revision + 1);
            let target = scratch.path().join(format!("approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(target.clone()).unwrap();
            let saved = editor.open_file(target).unwrap();
            let page = editor.page_layout(saved, 0..1).unwrap();
            assert!(page.pages[0].table_cells.iter().all(|cell| cell.row == 0));
            window.state.preview.borrow_mut().restore_history(false);
            let undone = version();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(version(), undone);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_manual_json_exchange_replays_in_both_formats() {
    use crate::file_dialog::VIEW_BACKUP_REQUEST;
    use crate::selection::Direction;
    use jueony_editor_native::{CharacterFormat, FontSlant, FontWeight, FormatBodyText, ParagraphAlignment, TextPosition,
        macro_replay::{BodySelectionProposal, DocumentMacro}};
    use std::fs;

    on_test_desktop("ManualExchange", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let directory = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 교환" },
        ).unwrap() else { panic!("workspace") };
        let local = MacroStore::open(&directory).unwrap();
        let sender = scratch.path().join("sender");
        fs::create_dir(&sender).unwrap();
        let sender = MacroStore::open(&sender).unwrap();
        let window = Window::create().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let drive = |command, name: &str, path: &Path, save_cancel, approval: Option<bool>| {
            let definitions = local.list(workspace).unwrap();
            MACRO_INDEX.set(definitions.iter().position(|entry| entry.name() == name).unwrap());
            VIEW_BACKUP_REQUEST.set(Some((path.to_owned(), save_cancel)));
            let mut steps = VecDeque::from([("저장된 반복 치환", command)]);
            if let Some(accept) = approval {
                steps.push_back(("반복 작업 기록 가져오기 확인", if accept { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for alignment in [None, Some(ParagraphAlignment::Center), Some(ParagraphAlignment::Right)] {
                let mut editor = jueony_editor_native::open();
                let blank = editor.create_document().unwrap();
                let version = editor.replace_text(ReplaceText {
                    version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "A synthetic",
                }).unwrap();
                let version = editor.set_paragraph_alignment(version, paragraph, ParagraphAlignment::Left).unwrap();
                let name = format!("{ext}-{alignment:?}");
                let doc = scratch.path().join(format!("{name}.{ext}"));
                editor.save_new_file(version, doc.clone()).unwrap();
                let original = fs::read(&doc).unwrap();
                let recipe = if let Some(target) = alignment {
                    DocumentMacro::align_paragraph(&editor, version, paragraph, target).unwrap()
                } else {
                    let mut recipe = DocumentMacro::default();
                    let selected = TextRange { paragraph, bytes: 0..1 };
                    let approved = BodySelectionProposal::preview(&editor, version, selected, "A", "B").unwrap().approve();
                    recipe.record_approved_body(&mut editor, version, approved).unwrap();
                    recipe
                };
                local.save(workspace, &name, "전", "후").unwrap();
                sender.save_recording(workspace, &name, &recipe).unwrap();
                let input = scratch.path().join(format!("{name}-input.json"));
                let output = scratch.path().join(format!("{name}-output.json"));
                sender.export_manual_recording(workspace, &name, &recipe, &input).unwrap();
                let original_json = fs::read(&input).unwrap();
                drive(657, &name, &input, false, Some(false));
                assert!(local.load_recording(workspace, &name).unwrap().is_none());
                let mut changed = original_json.clone();
                changed.push(b' ');
                REPLACE_EXCHANGE.set(Some((input.clone(), changed.clone())));
                drive(657, &name, &input, false, Some(true));
                assert!(local.load_recording(workspace, &name).unwrap().is_none());
                assert_eq!(fs::read(&input).unwrap(), changed);
                fs::write(&input, &original_json).unwrap();
                drive(657, &name, &input, false, Some(true));
                assert_eq!(local.load_recording(workspace, &name).unwrap(), Some(recipe));
                drive(656, &name, &output, true, None);
                assert!(!output.exists());
                drive(656, &name, &output, false, None);
                assert_eq!(fs::read(&output).unwrap(), original_json);
                fs::write(&output, b"occupied").unwrap();
                drive(656, &name, &output, false, None);
                assert_eq!(fs::read(&output).unwrap(), b"occupied");

                window.state.open_document_path(window.hwnd, doc.clone());
                let mut preview = window.state.preview.borrow_mut();
                if alignment.is_none() {
                    preview.return_from_story(TextPosition { paragraph, byte: 0 });
                    preview.move_horizontal(Direction::Right, true);
                }
                let initial = preview.paragraph_snapshot().unwrap().version;
                drop(preview);
                let (command, title) = if alignment.is_some() { (636, "문단 정렬 확인") }
                    else { (629, "본문 선택 치환 확인") };
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", command), (title, IDOK.0 as usize),
                ]), None, true);
                let mut preview = window.state.preview.borrow_mut();
                assert_eq!(preview.paragraph_snapshot().unwrap().version.revision, initial.revision + 1);
                let saved = scratch.path().join(format!("{name}-applied.{ext}"));
                preview.save_new_file(saved.clone()).unwrap();
                drop(preview);
                let opened = editor.open_file(saved).unwrap();
                if let Some(target) = alignment {
                    assert_eq!(editor.paragraph_alignment(opened, paragraph), Ok(target));
                } else {
                    assert_eq!(editor.paragraph(opened, paragraph), Ok("B synthetic"));
                }
                assert_eq!(fs::read(&doc).unwrap(), original);
            }

            let anchor = "가🧩나";
            let unrelated = "다른 문단";
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let first = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: unrelated,
            }).unwrap();
            let split = editor.split_paragraph(first, TextPosition { paragraph, byte: unrelated.len() }).unwrap();
            let target = split.caret.paragraph;
            let version = editor.replace_text(ReplaceText {
                version: split.version, range: TextRange { paragraph: target, bytes: 0..0 }, replacement: anchor,
            }).unwrap();
            let split = editor.split_paragraph(version, TextPosition { paragraph: target, byte: anchor.len() }).unwrap();
            let following = split.caret.paragraph;
            let following_text = "그대로 남을 문단";
            let version = editor.replace_text(ReplaceText {
                version: split.version, range: TextRange { paragraph: following, bytes: 0..0 }, replacement: following_text,
            }).unwrap();
            let version = editor.set_paragraph_alignment(version, following, ParagraphAlignment::Right).unwrap();
            let version = editor.set_body_character_format(FormatBodyText {
                version, range: TextRange { paragraph: target, bytes: 0..anchor.len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let mut anchor_geometry = editor.paragraph_geometry(version, target).unwrap();
            anchor_geometry.spacing_after = 1200;
            let version = editor.set_paragraph_geometry(version, target, anchor_geometry).unwrap();
            let following_geometry = editor.paragraph_geometry(version, following).unwrap();
            let source = scratch.path().join(format!("legacy-source.{ext}"));
            editor.save_new_file(version, source.clone()).unwrap();
            let source_bytes = fs::read(&source).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            window.state.preview.borrow_mut().return_from_story(TextPosition { paragraph, byte: 0 });
            let initial = window.state.preview.borrow().document_version();
            let record_path = scratch.path().join(format!("legacy-{ext}.json"));
            let legacy_record = |operation| serde_json::json!({
                "id": "legacy-record-001", "workspaceId": "legacy-office-001", "name": "레거시 합성",
                "createdAt": 42, "template": { "version": 1, "operations": [operation], "anchors": {"s0p0": anchor} },
            });
            let drive_legacy = |approval| {
                VIEW_BACKUP_REQUEST.set(Some((record_path.clone(), false)));
                let mut steps = VecDeque::from([("저장된 반복 치환", 684)]);
                if let Some(approve) = approval {
                    steps.push_back(("레거시 본문 재생 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
                }
                run_macro_steps(&window, steps, None, true);
                assert!(VIEW_BACKUP_REQUEST.take().is_none());
            };
            let replace = serde_json::to_vec(&legacy_record(serde_json::json!({
                "kind": "replace_body_text", "target": "s0p0", "start": 1, "count": 1, "text": "🚀",
            }))).unwrap();
            if format == DocumentFormat::Hwp {
                let mut duplicate_anchor = String::from_utf8(replace.clone()).unwrap();
                duplicate_anchor = duplicate_anchor.replace("\"s0p0\":", &format!("\"s0p0\":\"{anchor}\",\"s0p0\":"));
                fs::write(&record_path, duplicate_anchor).unwrap();
                drive_legacy(None);
                assert_eq!(window.state.preview.borrow().document_version(), initial);
                assert!(window.state.preview.borrow().notice().unwrap().contains("v1"));
            }
            fs::write(&record_path, &replace).unwrap();
            drive_legacy(Some(false));
            assert_eq!(window.state.preview.borrow().document_version(), initial);
            let mut stale = replace.clone();
            stale.push(b' ');
            REPLACE_EXCHANGE.set(Some((record_path.clone(), stale.clone())));
            drive_legacy(Some(true));
            assert_eq!(window.state.preview.borrow().document_version(), initial);
            assert_eq!(fs::read(&record_path).unwrap(), stale);

            let delete = serde_json::to_vec(&legacy_record(serde_json::json!({
                "kind": "delete_body_text", "target": "s0p0", "start": 1, "count": 1,
            }))).unwrap();
            for (json, expected) in [(&replace, "가🚀나"), (&delete, "가나")] {
                fs::write(&record_path, json).unwrap();
                let before = window.state.preview.borrow().document_version();
                drive_legacy(Some(true));
                let mut preview = window.state.preview.borrow_mut();
                assert_eq!(preview.document_version().revision, before.revision + 1);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, expected);
                preview.restore_history(false);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, anchor);
                preview.return_from_story(TextPosition { paragraph, byte: 0 });
                assert_eq!(preview.paragraph_snapshot().unwrap().text, unrelated);
                assert_eq!(fs::read(&record_path).unwrap(), json.as_slice());
            }
            assert_eq!(fs::read(&source).unwrap(), source_bytes);
            assert!(local.load_recording(workspace, "레거시 합성").unwrap().is_none());

            let added = ["삽입 🙂 첫째", "둘째 문단"];
            let append = serde_json::to_vec(&legacy_record(serde_json::json!({
                "kind": "insert_body_paragraphs", "after": "s0p0", "paragraphs": added,
            }))).unwrap();
            fs::write(&record_path, &append).unwrap();
            let before = window.state.preview.borrow().document_version();
            drive_legacy(Some(false));
            assert_eq!(window.state.preview.borrow().document_version(), before);
            drive_legacy(Some(true));
            let output = scratch.path().join(format!("legacy-appended.{ext}"));
            {
                let mut preview = window.state.preview.borrow_mut();
                assert_eq!(preview.document_version().revision, before.revision + 1);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, added[1]);
                preview.save_new_file(output.clone()).unwrap();
                preview.restore_history(false);
                preview.return_from_story(TextPosition { paragraph: target, byte: 0 });
                assert_eq!(preview.paragraph_snapshot().unwrap().text, anchor);
                preview.return_from_story(TextPosition { paragraph: following, byte: 0 });
                assert_eq!(preview.paragraph_snapshot().unwrap().text, following_text);
                let undone = preview.document_version();
                preview.restore_history(false);
                assert_eq!(preview.document_version(), undone);
            }
            let mut verifier = jueony_editor_native::open();
            let saved = verifier.open_file(output).unwrap();
            assert_eq!(verifier.paragraph(saved, paragraph), Ok(unrelated));
            for (offset, text) in [anchor, added[0], added[1]].into_iter().enumerate() {
                let inserted = Paragraph { index: target.index + offset, ..target };
                assert_eq!(verifier.paragraph(saved, inserted), Ok(text));
                assert_eq!(verifier.paragraph_geometry(saved, inserted), Ok(anchor_geometry));
                assert_eq!(verifier.body_character_format_at(saved, TextPosition { paragraph: inserted, byte: 0 }).unwrap().weight,
                    FontWeight::Bold);
            }
            let moved = Paragraph { index: following.index + added.len(), ..following };
            assert_eq!(verifier.paragraph(saved, moved), Ok(following_text));
            assert_eq!(verifier.paragraph_alignment(saved, moved), Ok(ParagraphAlignment::Right));
            assert_eq!(verifier.paragraph_geometry(saved, moved), Ok(following_geometry));
            assert_eq!(fs::read(&source).unwrap(), source_bytes);
            assert_eq!(fs::read(&record_path).unwrap(), append);
            assert!(local.load_recording(workspace, "레거시 합성").unwrap().is_none());

            window.state.open_document_path(window.hwnd, source.clone());
            window.state.preview.borrow_mut().return_from_story(TextPosition { paragraph, byte: 0 });
            let before = window.state.preview.borrow().document_version();
            if format == DocumentFormat::Hwp {
                for properties in [serde_json::json!({"bold":true,"fontSizePt":20}), serde_json::json!({"bold":null,"italic":true})] {
                    let invalid = serde_json::to_vec(&legacy_record(serde_json::json!({
                        "kind": "format_characters", "target": "s0p0", "properties": properties,
                    }))).unwrap();
                    fs::write(&record_path, invalid).unwrap();
                    drive_legacy(None);
                    assert_eq!(window.state.preview.borrow().document_version(), before);
                }
            }
            let character = serde_json::to_vec(&legacy_record(serde_json::json!({
                "kind": "format_characters", "target": "s0p0", "properties": {"bold": false, "italic": true},
            }))).unwrap();
            fs::write(&record_path, &character).unwrap();
            drive_legacy(Some(false));
            assert_eq!(window.state.preview.borrow().document_version(), before);
            drive_legacy(Some(true));
            let output = scratch.path().join(format!("legacy-character-format.{ext}"));
            let undo_output = scratch.path().join(format!("legacy-character-undo.{ext}"));
            {
                let mut preview = window.state.preview.borrow_mut();
                assert_eq!(preview.document_version().revision, before.revision + 1);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, anchor);
                preview.save_new_file(output.clone()).unwrap();
                preview.restore_history(false);
                let undone = preview.document_version();
                preview.restore_history(false);
                assert_eq!(preview.document_version(), undone);
                preview.save_new_file(undo_output.clone()).unwrap();
            }
            let saved = verifier.open_file(output).unwrap();
            let undone = verifier.open_file(undo_output).unwrap();
            assert_eq!(verifier.paragraph(saved, target), Ok(anchor));
            assert_eq!(verifier.paragraph(saved, following), Ok(following_text));
            assert_eq!(verifier.paragraph_geometry(saved, target), Ok(anchor_geometry));
            assert_eq!(verifier.paragraph_geometry(saved, following), Ok(following_geometry));
            for (byte, _) in anchor.char_indices() {
                let at = TextPosition { paragraph: target, byte };
                let applied = verifier.body_character_format_at(saved, at).unwrap();
                let undone = verifier.body_character_format_at(undone, at).unwrap();
                assert_eq!((applied.weight, applied.slant), (FontWeight::Regular, FontSlant::Italic));
                assert_eq!((undone.weight, undone.slant), (FontWeight::Bold, FontSlant::Upright));
            }
            assert_eq!(fs::read(&source).unwrap(), source_bytes);
            assert_eq!(fs::read(&record_path).unwrap(), character);

            let mut mixed_editor = jueony_editor_native::open();
            let mixed_base = mixed_editor.open_document(&source_bytes).unwrap();
            let mixed = mixed_editor.set_body_character_format(FormatBodyText {
                version: mixed_base, range: TextRange { paragraph: target, bytes: 0.."가".len() },
                format: CharacterFormat { weight: Some(FontWeight::Regular), slant: None },
            }).unwrap();
            let mixed_path = scratch.path().join(format!("legacy-mixed.{ext}"));
            mixed_editor.save_new_file(mixed, mixed_path.clone()).unwrap();
            window.state.open_document_path(window.hwnd, mixed_path);
            let before = window.state.preview.borrow().document_version();
            drive_legacy(None);
            assert_eq!(window.state.preview.borrow().document_version(), before);
            assert!(window.state.preview.borrow().notice().is_some());

            window.state.open_document_path(window.hwnd, source.clone());
            window.state.preview.borrow_mut().return_from_story(TextPosition { paragraph, byte: 0 });
            let before = window.state.preview.borrow().document_version();
            if format == DocumentFormat::Hwp {
                let unsupported = serde_json::to_vec(&legacy_record(serde_json::json!({
                    "kind": "format_paragraph", "target": "s0p0",
                    "properties": {"marginLeftMm": 5.08, "alignment": "center"},
                }))).unwrap();
                fs::write(&record_path, unsupported).unwrap();
                drive_legacy(None);
                assert_eq!(window.state.preview.borrow().document_version(), before);
                assert!(window.state.preview.borrow().notice().unwrap().contains("v1"));
            }

            let geometry = serde_json::to_vec(&legacy_record(serde_json::json!({
                "kind": "format_paragraph", "target": "s0p0",
                "properties": {"marginLeftMm": 5.08, "marginRightMm": 10.16, "indentMm": -0.015875},
            }))).unwrap();
            fs::write(&record_path, &geometry).unwrap();
            drive_legacy(Some(false));
            assert_eq!(window.state.preview.borrow().document_version(), before);
            drive_legacy(Some(true));
            let output = scratch.path().join(format!("legacy-paragraph-geometry.{ext}"));
            let undo_output = scratch.path().join(format!("legacy-paragraph-geometry-undo.{ext}"));
            {
                let mut preview = window.state.preview.borrow_mut();
                assert_eq!(preview.document_version().revision, before.revision + 1);
                assert_eq!(preview.paragraph_snapshot().unwrap().text, anchor);
                preview.save_new_file(output.clone()).unwrap();
                preview.restore_history(false);
                let undone = preview.document_version();
                preview.restore_history(false);
                assert_eq!(preview.document_version(), undone);
                preview.save_new_file(undo_output.clone()).unwrap();
            }
            let saved = verifier.open_file(output).unwrap();
            let undone = verifier.open_file(undo_output).unwrap();
            // The historical native record used raw -4 for the JS Math.round(-4.5) tie.
            let changed = jueony_editor_native::ParagraphGeometry { margin_left: 1440, margin_right: 2880, indent: -4, ..anchor_geometry };
            assert_eq!(verifier.paragraph_geometry(saved, target), Ok(changed));
            assert_eq!(verifier.paragraph_geometry(undone, target), Ok(anchor_geometry));
            assert_eq!(verifier.paragraph(saved, target), Ok(anchor));
            assert_eq!(verifier.paragraph(saved, following), Ok(following_text));
            assert_eq!(verifier.paragraph_geometry(saved, following), Ok(following_geometry));
            assert_eq!(verifier.paragraph_alignment(saved, following), Ok(ParagraphAlignment::Right));
            for (byte, _) in anchor.char_indices() {
                let at = TextPosition { paragraph: target, byte };
                let style = verifier.body_character_format_at(saved, at).unwrap();
                assert_eq!((style.weight, style.slant), (FontWeight::Bold, FontSlant::Upright));
            }
            assert_eq!(fs::read(&source).unwrap(), source_bytes);
            assert_eq!(fs::read(&record_path).unwrap(), geometry);

            window.state.open_document_path(window.hwnd, source.clone());
            window.state.preview.borrow_mut().return_from_story(TextPosition { paragraph, byte: 0 });
            let before = window.state.preview.borrow().document_version();
            if format == DocumentFormat::Hwp {
                let ragged = serde_json::to_vec(&legacy_record(serde_json::json!({
                    "kind": "create_table", "after": "s0p0", "resultId": "grid_1", "rows": [["하나","둘"],["셋"]],
                }))).unwrap();
                fs::write(&record_path, ragged).unwrap();
                drive_legacy(None);
                assert_eq!(window.state.preview.borrow().document_version(), before);
                assert!(window.state.preview.borrow().notice().unwrap().contains("v1"));
            }
            let cell_values = [["한글 🙂", ""], ["값,2", "끝"]];
            let table_record = serde_json::to_vec(&legacy_record(serde_json::json!({
                "kind": "create_table", "after": "s0p0", "resultId": "grid_1", "rows": cell_values,
            }))).unwrap();
            fs::write(&record_path, &table_record).unwrap();
            let output = scratch.path().join(format!("legacy-inserted-table.{ext}"));
            let undo_output = scratch.path().join(format!("legacy-table-undo.{ext}"));
            if format == DocumentFormat::Hwp {
                drive_legacy(None);
                let mut preview = window.state.preview.borrow_mut();
                assert!(preview.notice().unwrap().contains("임시 사본"));
                assert_eq!(preview.document_version(), before);
                assert_eq!(preview.file_path(), Some(source.as_path()));
                assert!(!preview.has_unsaved_changes());
                assert!(preview.page().unwrap().table_cells.is_empty());
                assert_eq!(preview.paragraph_snapshot().unwrap().text, unrelated);
                preview.restore_history(false);
                assert_eq!(preview.document_version(), before);
                assert!(!output.exists() && !undo_output.exists());
            } else {
                drive_legacy(Some(false));
                assert_eq!(window.state.preview.borrow().document_version(), before);
                drive_legacy(Some(true));
                {
                    let mut preview = window.state.preview.borrow_mut();
                    assert_eq!(preview.document_version().revision, before.revision + 1);
                    assert_eq!(preview.paragraph_snapshot().unwrap().text, anchor);
                    preview.save_new_file(output.clone()).unwrap();
                    preview.restore_history(false);
                    let undone = preview.document_version();
                    preview.restore_history(false);
                    assert_eq!(preview.document_version(), undone);
                    preview.save_new_file(undo_output.clone()).unwrap();
                }
                let saved = verifier.open_file(output).unwrap();
                let undone = verifier.open_file(undo_output).unwrap();
                let tables = verifier.tables(saved, following).unwrap();
                let [table] = tables.as_slice() else { panic!("one table in the inserted paragraph") };
                let layout = verifier.page_layout(saved, 0..1).unwrap();
                assert_eq!(layout.total_pages, 1);
                assert_eq!(layout.pages[0].table_cells.iter().filter(|cell| cell.table == *table).count(), 4);
                for (row, values) in cell_values.iter().enumerate() {
                    for (column, value) in values.iter().enumerate() {
                        let cell = jueony_editor_native::CellParagraph { table: *table, row: row as u16, column: column as u16, paragraph: 0 };
                        assert_eq!(verifier.cell_paragraph(saved, cell), Ok(*value));
                    }
                }
                let spacer = Paragraph { index: following.index + 1, ..following };
                let next = Paragraph { index: following.index + 2, ..following };
                assert_eq!(verifier.paragraph(saved, spacer), Ok(""));
                assert_eq!(verifier.paragraph(saved, next), Ok(following_text));
                assert_eq!(verifier.paragraph_geometry(saved, next), Ok(following_geometry));
                assert_eq!(verifier.paragraph_alignment(saved, next), Ok(ParagraphAlignment::Right));
                assert_eq!(verifier.paragraph_geometry(saved, target), Ok(anchor_geometry));
                assert_eq!(verifier.body_character_format_at(saved, TextPosition { paragraph: target, byte: 0 }).unwrap().weight, FontWeight::Bold);
                assert_eq!(verifier.paragraph(undone, following), Ok(following_text));
                assert!(verifier.tables(undone, following).unwrap().is_empty());
            }
            assert_eq!(fs::read(&source).unwrap(), source_bytes);
            assert_eq!(fs::read(&record_path).unwrap(), table_record);

            let mut paired = legacy_record(serde_json::json!({}));
            paired["template"]["operations"] = serde_json::json!([
                {"kind":"delete_body_text", "target":"s7p2", "start":0, "count":1},
                {"kind":"replace_body_text", "target":"s8p6", "start":1, "count":1, "text":"🚀"},
            ]);
            paired["template"]["anchors"] = serde_json::json!({"s7p2":following_text, "s8p6":anchor});
            let paired_bytes = serde_json::to_vec(&paired).unwrap();
            let before = window.state.preview.borrow().document_version();
            let mut aliased = paired;
            aliased["template"]["anchors"]["s7p2"] = serde_json::json!(anchor);
            fs::write(&record_path, serde_json::to_vec(&aliased).unwrap()).unwrap();
            drive_legacy(None);
            assert_eq!(window.state.preview.borrow().document_version(), before);
            assert!(window.state.preview.borrow().notice().unwrap().contains("같은 본문 문단"));

            fs::write(&record_path, &paired_bytes).unwrap();
            drive_legacy(Some(false));
            assert_eq!(window.state.preview.borrow().document_version(), before);
            let (old_review, new_review) = MASTER_REVIEW.take().unwrap();
            assert!(old_review.contains("legacy-office-001"));
            assert!(old_review.contains("구역 1 · 문단 3") && old_review.contains(following_text));
            assert!(old_review.contains("구역 1 · 문단 2") && old_review.contains(anchor));
            let changed_following = "대로 남을 문단";
            let changed_target = "가🚀나";
            assert!(new_review.contains(changed_following) && new_review.contains(changed_target));
            let mut stale_pair = paired_bytes.clone();
            stale_pair.push(b' ');
            REPLACE_EXCHANGE.set(Some((record_path.clone(), stale_pair.clone())));
            drive_legacy(Some(true));
            assert_eq!(window.state.preview.borrow().document_version(), before);
            assert_eq!(fs::read(&record_path).unwrap(), stale_pair);

            fs::write(&record_path, &paired_bytes).unwrap();
            drive_legacy(Some(true));
            let pair_output = scratch.path().join(format!("legacy-paired.{ext}"));
            {
                let mut preview = window.state.preview.borrow_mut();
                assert_eq!(preview.document_version().revision, before.revision + 1);
                preview.save_new_file(pair_output.clone()).unwrap();
                preview.restore_history(false);
                for (paragraph, expected) in [(target, anchor), (following, following_text), (paragraph, unrelated)] {
                    preview.return_from_story(TextPosition { paragraph, byte: 0 });
                    assert_eq!(preview.paragraph_snapshot().unwrap().text, expected);
                }
                let undone = preview.document_version();
                preview.restore_history(false);
                assert_eq!(preview.document_version(), undone);
            }
            let pair_saved = verifier.open_file(pair_output).unwrap();
            assert_eq!(verifier.paragraph(pair_saved, paragraph), Ok(unrelated));
            assert_eq!(verifier.paragraph(pair_saved, target), Ok(changed_target));
            assert_eq!(verifier.paragraph(pair_saved, following), Ok(changed_following));
            assert_eq!(verifier.paragraph_geometry(pair_saved, target), Ok(anchor_geometry));
            assert_eq!(verifier.paragraph_geometry(pair_saved, following), Ok(following_geometry));
            assert_eq!(verifier.paragraph_alignment(pair_saved, following), Ok(ParagraphAlignment::Right));
            for (byte, _) in changed_target.char_indices() {
                let at = TextPosition { paragraph: target, byte };
                assert_eq!(verifier.body_character_format_at(pair_saved, at).unwrap().weight, FontWeight::Bold);
            }
            assert_eq!(fs::read(&source).unwrap(), source_bytes);
            assert_eq!(fs::read(&record_path).unwrap(), paired_bytes);
            assert!(local.load_recording(workspace, "레거시 합성").unwrap().is_none());

            let doubled = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..unrelated.len() }, replacement: anchor,
            }).unwrap();
            let duplicate = scratch.path().join(format!("legacy-duplicate.{ext}"));
            editor.save_new_file(doubled, duplicate.clone()).unwrap();
            window.state.open_document_path(window.hwnd, duplicate);
            let before = window.state.preview.borrow().document_version();
            fs::write(&record_path, &paired_bytes).unwrap();
            drive_legacy(None);
            assert_eq!(window.state.preview.borrow().document_version(), before);
            assert!(window.state.preview.borrow().notice().unwrap().contains("여러 개"));
            fs::write(&record_path, &delete).unwrap();
            drive_legacy(None);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.document_version(), before);
            assert!(preview.notice().unwrap().contains("여러 개"));
        }

        window.state.enable_document_tabs(window.hwnd).unwrap();
        let original_path = scratch.path().join("legacy-source.hwpx");
        assert!(window.state.create_document_tab(window.hwnd, Some(original_path.clone())));
        let original_bytes = fs::read(&original_path).unwrap();
        let (original_version, original_text) = {
            let mut preview = window.state.preview.borrow_mut();
            preview.return_from_story(TextPosition { paragraph, byte: 0 });
            assert!(preview.insert_character('임'));
            assert!(preview.has_unsaved_changes());
            window.state.sync_active_tsf(&mut preview);
            let snapshot = preview.paragraph_snapshot().unwrap();
            (snapshot.version, snapshot.text.to_owned())
        };
        let original_tab = window.state.active_document_tab().unwrap();
        let tab_count = || window.state.tabs.borrow().as_ref().unwrap().session.entries().len();
        let count = tab_count();
        let draft_path = scratch.path().join("legacy-new-document.json");
        let paragraphs = ["  새 문서 🙂  ", "", "끝 한글"];
        let operation = serde_json::json!({"kind":"create_document","paragraphs":paragraphs});
        let record = serde_json::json!({
            "id":"legacy-new-document-001", "workspaceId":"legacy-office-001", "name":"레거시 새 초안",
            "createdAt":42, "template":{"version":1,"operations":[operation],"anchors":{}},
        });
        let drive_draft = |approval: Option<bool>| {
            VIEW_BACKUP_REQUEST.set(Some((draft_path.clone(), false)));
            let mut steps = VecDeque::from([("저장된 반복 치환", 684)]);
            if let Some(accept) = approval {
                steps.push_back(("레거시 새 문서 재생 확인", if accept { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };
        let still_original = || {
            assert_eq!(tab_count(), count);
            assert_eq!(window.state.active_document_tab(), Some(original_tab));
            let preview = window.state.preview.borrow();
            assert_eq!(preview.document_version(), original_version);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, original_text);
        };
        let mut extra_anchor = record.clone();
        extra_anchor["template"]["anchors"] = serde_json::json!({"s0p0": "기준"});
        fs::write(&draft_path, serde_json::to_vec(&extra_anchor).unwrap()).unwrap();
        drive_draft(None);
        still_original();
        let mut mixed = record.clone();
        mixed["template"]["operations"].as_array_mut().unwrap().push(serde_json::json!({
            "kind":"replace_body_text","target":"s0p0","start":0,"count":1,"text":"다",
        }));
        fs::write(&draft_path, serde_json::to_vec(&mixed).unwrap()).unwrap();
        drive_draft(None);
        still_original();

        let approved_bytes = serde_json::to_vec(&record).unwrap();
        fs::write(&draft_path, &approved_bytes).unwrap();
        drive_draft(Some(false));
        still_original();
        let (before, after) = MASTER_REVIEW.take().unwrap();
        assert!(before.contains("legacy-office-001"));
        assert!(after.contains("제목 없는 새 탭") && after.contains(paragraphs[0]) && after.contains(paragraphs[2]));
        let mut changed = approved_bytes.clone();
        changed.push(b' ');
        REPLACE_EXCHANGE.set(Some((draft_path.clone(), changed.clone())));
        drive_draft(Some(true));
        still_original();
        assert_eq!(fs::read(&draft_path).unwrap(), changed);
        fs::write(&draft_path, &approved_bytes).unwrap();

        let mut peer = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) = peer.apply(WorkspaceCommand::CreateWorkspace { name: "다른 초안 업무" }).unwrap()
            else { panic!("second workspace") };
        peer.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let profile_for_switch = profile.clone();
        BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
            WorkspaceStore::open(&profile_for_switch).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        })));
        drive_draft(Some(true));
        still_original();
        WorkspaceStore::open(&profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

        drive_draft(Some(true));
        let new_tab = window.state.active_document_tab().unwrap();
        assert_ne!(new_tab, original_tab);
        assert_eq!(tab_count(), count + 1);
        {
            let tabs = window.state.tabs.borrow();
            let old = tabs.as_ref().unwrap().session.parked_preview(original_tab).unwrap();
            assert_eq!(old.document_version(), original_version);
            assert_eq!(old.paragraph_snapshot().unwrap().text, original_text);
            assert!(old.has_unsaved_changes());
        }
        let mut preview = window.state.preview.borrow_mut();
        assert!(preview.file_path().is_none());
        assert!(preview.has_unsaved_changes());
        preview.restore_history(false);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "");
        assert!(preview.file_path().is_none());
        assert_eq!(window.state.active_document_tab(), Some(new_tab));
        let undone = preview.document_version();
        preview.restore_history(false);
        assert_eq!(preview.document_version(), undone);
        preview.restore_history(true);
        for ext in ["hwp", "hwpx"] {
            let output = scratch.path().join(format!("legacy-draft.{ext}"));
            preview.save_new_file(output.clone()).unwrap();
            let mut reopened = jueony_editor_native::open();
            let saved = reopened.open_file(output).unwrap();
            for (index, expected) in paragraphs.into_iter().enumerate() {
                assert_eq!(reopened.paragraph(saved, Paragraph { index, ..paragraph }), Ok(expected));
            }
        }
        assert_eq!(fs::read(&original_path).unwrap(), original_bytes);
        assert_eq!(fs::read(&draft_path).unwrap(), approved_bytes);
        assert!(local.load_recording(workspace, "레거시 새 초안").unwrap().is_none());
        drop(preview);

        let mut variable_record = record;
        variable_record["template"]["operations"][0]["paragraphs"] = serde_json::json!([
            "수신: {{수신 기관}}", "제목: {{{제목}}", "{{수신 기관}}",
        ]);
        let variable_record = serde_json::to_vec(&variable_record).unwrap();
        fs::write(&draft_path, &variable_record).unwrap();
        let current = window.state.preview.borrow().document_version();
        let count_with_draft = tab_count();
        let unchanged = || {
            assert_eq!(tab_count(), count_with_draft);
            assert_eq!(window.state.active_document_tab(), Some(new_tab));
            assert_eq!(window.state.preview.borrow().document_version(), current);
        };
        let variables_title = "레거시 새 문서 변수";
        let review_title = "레거시 새 문서 재생 확인";
        let run_values = |values: &str, dialogs: &[(&str, usize)]| {
            set_macro_test_input(Some(values));
            VIEW_BACKUP_REQUEST.set(Some((draft_path.clone(), false)));
            let steps = std::iter::once(("저장된 반복 치환", 684)).chain(dialogs.iter().copied()).collect();
            run_macro_steps(&window, steps, None, true);
            set_macro_test_input(None);
            assert!(VIEW_BACKUP_REQUEST.take().is_none());
        };
        let accept = IDOK.0 as usize;
        let cancel = IDCANCEL.0 as usize;
        let input = "수신 기관=  업무🙂=본부  \r\n제목={{수신 기관}}";
        for invalid in ["수신 기관=누락", "수신 기관=한 곳\r\n제목=제목\r\n수신 기관=중복", "수신 기관=한 곳\r\n제목=제목\r\n다른 이름=이름"] {
            run_values(invalid, &[(variables_title, accept), (variables_title, cancel)]);
            unchanged();
        }
        run_values(input, &[(variables_title, accept), (review_title, cancel)]);
        unchanged();

        let mut altered = variable_record.clone();
        altered.push(b' ');
        REPLACE_EXCHANGE.set(Some((draft_path.clone(), altered.clone())));
        run_values(input, &[(variables_title, accept)]);
        unchanged();
        assert_eq!(fs::read(&draft_path).unwrap(), altered);
        fs::write(&draft_path, &variable_record).unwrap();

        run_values(input, &[(variables_title, accept), (review_title, accept)]);
        let parameter_tab = window.state.active_document_tab().unwrap();
        assert_ne!(parameter_tab, new_tab);
        assert_eq!(tab_count(), count_with_draft + 1);
        let (_, approved) = MASTER_REVIEW.take().unwrap();
        assert!(approved.contains("수신:   업무🙂=본부  ") && approved.contains("제목: {{{수신 기관}}"));
        let output = scratch.path().join("legacy-draft-with-variables.hwpx");
        {
            let mut preview = window.state.preview.borrow_mut();
            assert!(preview.file_path().is_none());
            preview.save_new_file(output.clone()).unwrap();
            preview.restore_history(false);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, "");
            assert_eq!(window.state.active_document_tab(), Some(parameter_tab));
            let undone = preview.document_version();
            preview.restore_history(false);
            assert_eq!(preview.document_version(), undone);
        }
        let mut reopened = jueony_editor_native::open();
        let saved = reopened.open_file(output).unwrap();
        for (index, expected) in ["수신:   업무🙂=본부  ", "제목: {{{수신 기관}}", "  업무🙂=본부  "].into_iter().enumerate() {
            assert_eq!(reopened.paragraph(saved, Paragraph { index, ..paragraph }), Ok(expected));
        }
        assert_eq!(fs::read(&draft_path).unwrap(), variable_record);
        assert_eq!(fs::read(&original_path).unwrap(), original_bytes);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_plain_line_recording_reads_literal_text_and_replays() {
    use jueony_editor_native::TextPosition;
    on_test_desktop("PlainLineMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let macros = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let macros = MacroStore::open(&macros).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile).unwrap();
        let window = Window::create().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let body = "가🧩나";
        let line = "새🙂 ${literal}";
        let at = TextPosition { paragraph, byte: "가🧩".len() };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace") };
            macros.save(workspace, "입력", "x", "y").unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let seed = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: body,
            }).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            let before = editor.encode_document(seed, format).unwrap();
            std::fs::write(&source, &before).unwrap();
            let open = || {
                window.state.open_document_path(window.hwnd, source.clone());
                window.state.preview.borrow_mut().return_from_story(at);
            };
            let current = || {
                let preview = window.state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                (snapshot.version, snapshot.text.to_owned())
            };
            let record = |approval| {
                DRAFT_VALUES.set(Some(line.encode_utf16().chain([0]).collect()));
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 659), ("본문 한 줄 입력 기록", IDOK.0 as usize),
                    ("본문 선택 치환 확인", approval),
                ]), None, true);
                DRAFT_VALUES.set(None);
            };
            open();
            record(IDCANCEL.0 as usize);
            assert!(macros.load_recording(workspace, "입력").unwrap().is_none());
            assert_eq!(current().1, body);
            record(IDOK.0 as usize);
            let expected = format!("가🧩{line}나");
            assert_eq!(current().1, expected);
            assert!(macros.load_recording(workspace, "입력").unwrap().is_some());
            open();
            let initial = current();
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 629), ("본문 선택 치환 확인", IDOK.0 as usize),
            ]), None, true);
            assert_eq!(current().0.revision, initial.0.revision + 1);
            assert_eq!(current().1, expected);
            let target = scratch.path().join(format!("result.{ext}"));
            window.state.preview.borrow_mut().save_new_file(target.clone()).unwrap();
            let saved = editor.open_file(target).unwrap();
            assert_eq!(editor.paragraph(saved, paragraph).unwrap(), expected);
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(current().1, body);
            assert_eq!(std::fs::read(source).unwrap(), before);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn section_page_setup_recording_keeps_edit_and_publication_atomic() {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    use jueony_editor_native::{PageLength, macro_replay::DocumentMacro};
    use std::os::windows::fs::OpenOptionsExt;

    on_test_desktop("SectionPaperAtomic", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records_dir = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let store = MacroStore::open(&records_dir).unwrap();
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        let current = || window.state.preview.borrow().current_page_setup().unwrap();
        let history = |redo| window.state.preview.borrow_mut().restore_history(redo);
        let stamp = || {
            let preview = window.state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            (snapshot.version, snapshot.paragraph, snapshot.caret, snapshot.anchor)
        };
        let run = |record: bool, approve: bool| {
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 620 } else { 621 })]);
            if record { steps.push_back(("용지 설정", IDOK.0 as usize)); }
            steps.push_back(("구역 용지 기록 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            run_macro_steps(&window, steps, None, true);
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            let name = "a-paper";
            store.save(workspace, name, "원본", "변경").unwrap();
            let mut legacy = DocumentMacro::default();
            legacy.add_replacement("원본", "변경").unwrap();
            store.insert_recording(workspace, "z-legacy", &legacy).unwrap();
            let records = records_dir.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let original_records = std::fs::read(&records).unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let seeded = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성 원본",
            }).unwrap();
            let source = scratch.path().join(format!("paper-source.{ext}"));
            let bytes = editor.encode_document(seeded, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let (version, section, original) = current();
            let mut before = original;
            before.margins.right = PageLength(original.margins.right.0 + 300);
            window.state.preview.borrow_mut().apply_page_setup(version, section, before).unwrap();
            let mut redo = before;
            redo.margins.bottom = PageLength(before.margins.bottom.0 + 300);
            let version = current().0;
            window.state.preview.borrow_mut().apply_page_setup(version, section, redo).unwrap();
            history(false);
            assert_eq!(current().2, before);
            let mut after = before;
            after.margins.left = PageLength(before.margins.left.0 + 700);
            set_macro_test_input(Some(&crate::page_setup_dialog::format_mm(after.margins.left)));
            let stable = current();
            let selection = stamp();

            run(true, false);
            assert_eq!(current(), stable);
            let lock_path = records_dir.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let blocker = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(lock_path).unwrap();
            run(true, true);
            drop(blocker);
            assert_eq!(current(), stable);
            assert_eq!(stamp(), selection);
            assert_eq!(std::fs::read(&records).unwrap(), original_records);
            assert!(store.load_recording(workspace, name).unwrap().is_none());

            let dir = records_dir.clone();
            let legacy_claim = legacy.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                MacroStore::open(&dir).unwrap().insert_recording(workspace, name, &legacy_claim).unwrap();
            })));
            run(true, true);
            assert_eq!(current(), stable);
            assert_eq!(stamp(), selection);
            assert_eq!(store.load_recording(workspace, name).unwrap(), Some(legacy));
            std::fs::write(&records, &original_records).unwrap();

            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true, true);
            assert_eq!(current(), stable);
            assert_eq!(stamp(), selection);
            assert_eq!(std::fs::read(&records).unwrap(), original_records);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            history(true);
            assert_eq!(current().2, redo);
            history(false);
            assert_eq!(current().2, before);
            history(false);
            assert_eq!(current().2, original);
            history(true);
            assert_eq!(current().2, before);

            let author = current().0;
            run(true, true);
            assert_eq!(current().0.revision, author.revision + 1);
            assert_eq!(current().2, after);
            let saved_records = std::fs::read(&records).unwrap();
            let output = scratch.path().join(format!("paper-approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.section_page_setup(reopened, section), Ok(after));
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("합성 원본"));
            history(false);
            assert_eq!(current().2, before);

            let replay = current();
            run(false, false);
            assert_eq!(current(), replay);
            let lock_path = records_dir.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let blocker = std::fs::OpenOptions::new().write(true).share_mode(0).open(lock_path).unwrap();
            run(false, true);
            drop(blocker);
            assert_eq!(current().0.revision, replay.0.revision + 1);
            assert_eq!(current().2, after);
            assert_eq!(std::fs::read(&records).unwrap(), saved_records);
            history(false);
            assert_eq!(current().2, before);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            let old = store.load_recording(workspace, name).unwrap().unwrap();
            let definition = store.list(workspace).unwrap().into_iter().find(|item| item.name() == name).unwrap();
            let mut competitor = DocumentMacro::default();
            competitor.add_replacement("원본", "선점").unwrap();
            let baseline = std::fs::read(&records).unwrap();
            let mut concurrent: serde_json::Value = serde_json::from_slice(&baseline).unwrap();
            let entries = concurrent["definitions"].as_array_mut().unwrap();
            entries.iter_mut().find(|entry| entry["name"] == name).unwrap()["recipe"] =
                serde_json::to_value(&competitor).unwrap();
            let changed = serde_json::to_vec(&concurrent).unwrap();
            let path = records.clone();
            let published = changed.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || std::fs::write(path, published).unwrap())));
            let unchanged = stamp();
            run(true, true);
            assert_eq!(stamp(), unchanged);
            assert_eq!(current().2, before);
            assert!(matches!(store.save_reviewed_recording(&definition, Some(&old), &old),
                Err(jueony_editor_native::macro_store::MacroStoreError::ChangedRecording)));
            assert!(matches!(store.insert_recording_for_reviewed_definition(&definition, &competitor),
                Err(jueony_editor_native::macro_store::MacroStoreError::NameInUse)));
            assert!(store.save_recording(workspace, name, &competitor).is_ok());
            assert_eq!(std::fs::read(&records).unwrap(), changed);
            std::fs::write(&records, &baseline).unwrap();

            let mut next = after;
            next.margins.left = PageLength(after.margins.left.0 + 300);
            set_macro_test_input(Some(&crate::page_setup_dialog::format_mm(next.margins.left)));
            run(true, true);
            assert_eq!(stamp(), unchanged);
            assert_eq!(current().2, before);
            assert_eq!(std::fs::read(&records).unwrap(), baseline);

            set_macro_test_input(Some(&crate::page_setup_dialog::format_mm(after.margins.left)));
            run(true, true);
            assert_eq!(current().2, after);
            assert_eq!(std::fs::read(&records).unwrap(), baseline);
            let replacement = scratch.path().join(format!("paper-rerecorded.{ext}"));
            window.state.preview.borrow_mut().save_new_file(replacement.clone()).unwrap();
            let reopened = editor.open_file(replacement).unwrap();
            assert_eq!(editor.section_page_setup(reopened, section), Ok(after));
            history(false);
            assert_eq!(current().2, before);
        }
        set_macro_test_input(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn section_background_recording_rolls_back_when_publication_fails() {
    use jueony_editor_native::macro_replay::DocumentMacro;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    use std::os::windows::fs::OpenOptionsExt;

    on_test_desktop("BackgroundAtomic", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records_dir = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let store = MacroStore::open(&records_dir).unwrap();
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        let current = || window.state.preview.borrow().current_solid_background(None).unwrap();
        let run = |record: bool, approve: bool| {
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 630 } else { 631 })]);
            if record { steps.push_back(("구역 단색 배경 기록", IDOK.0 as usize)); }
            steps.push_back(("구역 단색 배경 기록 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            run_macro_steps(&window, steps, None, true);
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace creation") };
            store.save(workspace, "a-background", "원본", "변경").unwrap();
            let mut old = DocumentMacro::default();
            old.add_replacement("원본", "변경").unwrap();
            store.insert_recording(workspace, "z-legacy", &old).unwrap();
            let path = records_dir.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let original_records = std::fs::read(&path).unwrap();
            let mut editor = jueony_editor_native::open();
            let created = editor.create_document().unwrap();
            let source = scratch.path().join(format!("background-source.{ext}"));
            let bytes = editor.encode_document(created, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let before = current();
            run(true, false);
            assert_eq!(current(), before);
            let gate = records_dir.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(&gate).unwrap();
            run(true, true);
            drop(lock);
            assert_eq!(current(), before);
            assert_eq!(std::fs::read(&path).unwrap(), original_records);
            assert!(store.load_recording(workspace, "a-background").unwrap().is_none());
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current(), before);
            run(true, true);
            let (target, color) = current();
            assert_eq!(target.0.revision, before.0.0.revision + 1);
            assert_eq!(color, Some([207, 229, 250]));
            let saved = std::fs::read(&path).unwrap();
            let output = scratch.path().join(format!("background-approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let version = editor.open_file(output).unwrap();
            assert_eq!(editor.section_solid_background(version, 0), Ok(color));
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current().1, before.1);
            let restored = current();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current(), restored);
            let lock = std::fs::OpenOptions::new().write(true).share_mode(0).open(gate).unwrap();
            run(false, true);
            drop(lock);
            assert_eq!(current().1, color);
            assert_eq!(std::fs::read(&path).unwrap(), saved);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            window.state.preview.borrow_mut().restore_history(false);
            let prior = current();
            let old = store.load_recording(workspace, "a-background").unwrap().unwrap();
            let gate = records_dir.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            set_macro_test_input(Some("#CFE5FA"));
            let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
            run(true, true);
            drop(lock);
            assert_eq!(current(), prior);
            assert_eq!(std::fs::read(&path).unwrap(), saved);
            window.state.preview.borrow_mut().restore_history(true);
            assert_eq!(current().1, color);
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current().1, before.1);
            let prior = current();
            set_macro_test_input(Some("#D8E8F0"));
            run(true, true);
            assert_eq!(current(), prior);
            assert_eq!(std::fs::read(&path).unwrap(), saved);
            set_macro_test_input(Some("#CFE5FA"));
            run(true, true);
            assert_eq!(current().1, color);
            assert_eq!(store.load_recording(workspace, "a-background").unwrap().unwrap(), old);
            assert_eq!(std::fs::read(&path).unwrap(), saved);
            let replacement = scratch.path().join(format!("background-replaced.{ext}"));
            window.state.preview.borrow_mut().save_new_file(replacement.clone()).unwrap();
            let reopened = editor.open_file(replacement).unwrap();
            assert_eq!(editor.section_solid_background(reopened, 0), Ok(color));
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current().1, before.1);
            set_macro_test_input(None);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn section_default_tabs_macro_records_replays_and_rolls_back() {
    use jueony_editor_native::{PageLength, TextPosition,
        workspaces::{FolderRelativePath, WorkspaceMutations}};
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;

    on_test_desktop("SectionTabsMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records_dir = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&records_dir).unwrap();
        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let current = || window.state.preview.borrow().current_section_tabs().unwrap();
        let undo = || window.state.preview.borrow_mut().restore_history(false);
        let run = |record, input: Option<&str>, approval: Option<bool>| {
            set_macro_test_input(input);
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 668 } else { 669 })]);
            if record { steps.push_back(("구역 기본 탭 간격", IDOK.0 as usize)); }
            if let Some(allowed) = approval {
                steps.push_back(("구역 기본 탭 기록 확인", if allowed { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let mut editor = jueony_editor_native::open();
        let fixture = editor.open_document(include_bytes!("../tests/fixtures/section-default-tabs.hwpx")).unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let other = Paragraph { section: 1, index: 0 };
        let at = TextPosition { paragraph: first, byte: "가\t".len() };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext }).unwrap() else { panic!("workspace creation") };
            let root = scratch.path().join(ext);
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let name = "기본 탭";
            store.save(workspace, name, "원본", "변경").unwrap();
            let source = root.join(format!("tabs-source.{ext}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let original = editor.open_document(&bytes).unwrap();
            let original_layout = editor.page_layout(original, 0..2).unwrap();
            let original_x = editor.caret_rect(original, at).unwrap().x;
            let neighbor = editor.section_default_tab_spacing(original, 1).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let before = current();
            assert_eq!(before.1, 0);
            let goal = PageLength(6500);
            let first_selection = {
                let preview = window.state.preview.borrow();
                let fingerprint = preview.view_source().unwrap().1;
                (fingerprint, preview.capture_view_selection(fingerprint).unwrap())
            };
            let second = TextPosition { paragraph: other, byte: 0 };
            let second_selection = jueony_editor_native::view_preferences::StoredBodySelection::capture(
                first_selection.0, second, second, |paragraph| editor.paragraph(original, paragraph).ok(),
            ).unwrap();

            run(true, Some(&before.2.0.to_string()), None);
            run(true, Some("6500"), Some(false));
            assert_eq!(current(), before);

            let owner = window.hwnd;
            let fingerprint = first_selection.0;
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                let mut preview = state.preview.borrow_mut();
                preview.restore_view_selection(fingerprint, second_selection);
                assert_eq!(preview.current_section_tabs().unwrap().1, 1);
            })));
            run(true, Some("6500"), Some(true));
            assert_eq!(current().1, 1);
            window.state.preview.borrow_mut().restore_view_selection(first_selection.0, first_selection.1);
            assert_eq!(current(), before);

            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true, Some("6500"), Some(true));
            assert_eq!(current(), before);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();

            let profile = profiles.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceStore::open(&profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
            })));
            run(true, Some("6500"), Some(true));
            assert_eq!(current(), before);
            workspaces = WorkspaceStore::open(&profiles).unwrap();
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

            let workspace_root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap().clone();
            let protect = || WorkspaceMutations::for_workspace(&workspace_root, &profiles, workspace).unwrap();
            let (path, directory) = (workspace_root.clone(), profiles.clone());
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceMutations::for_workspace(&path, &directory, workspace).unwrap()
                    .protect_directory(&FolderRelativePath::root(), true).unwrap();
            })));
            run(true, Some("6500"), Some(true));
            assert_eq!(current(), before);
            protect().protect_directory(&FolderRelativePath::root(), false).unwrap();

            let service = std::rc::Rc::new(window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap());
            let during_review = service.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || assert!(during_review.start().unwrap()))));
            run(true, Some("6500"), Some(true));
            assert!(window.state.tsf_is_composing());
            service.end().unwrap();
            assert_eq!(current(), before);

            let gate = records_dir.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let blocker = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
            run(true, Some("6500"), Some(true));
            drop(blocker);
            assert_eq!(current(), before);
            assert!(store.load_recording(workspace, name).unwrap().is_none());
            undo();
            assert_eq!(current(), before);

            run(true, Some("6500"), Some(true));
            assert_eq!(current().0.revision, before.0.revision + 1);
            assert_eq!(current().2, goal);
            let records = records_dir.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let published = std::fs::read(&records).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&published).unwrap()["schema"], 21);

            let recording = store.load_recording(workspace, name).unwrap().unwrap();
            let replayed = recording.replay(&bytes, format, &Default::default()).unwrap();
            let mut copy = jueony_editor_native::open();
            let replayed = copy.open_document(&replayed).unwrap();
            assert_eq!(copy.section_default_tab_spacing(replayed, 0), Ok(goal));
            assert_eq!(copy.section_default_tab_spacing(replayed, 1), Ok(neighbor));
            assert_eq!(copy.page_layout(replayed, 0..2).unwrap().pages[1], original_layout.pages[1]);
            assert_eq!(copy.paragraph_tabs(replayed, other), editor.paragraph_tabs(original, other));
            for paragraph in [first, other] {
                assert_eq!(copy.paragraph(replayed, paragraph), editor.paragraph(original, paragraph));
            }
            let mismatch_source = copy.open_document(&bytes).unwrap();
            let mismatch = copy.set_section_default_tab_spacing(mismatch_source, 0, PageLength(before.2.0 + 10)).unwrap();
            let mismatch = copy.encode_document(mismatch, format).unwrap();
            assert_eq!(recording.replay(&mismatch, format, &Default::default()),
                Err(jueony_editor_native::macro_replay::ReplayError::ChangedSectionTabs));
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            let output = scratch.path().join(format!("tabs-approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.section_default_tab_spacing(reopened, 0), Ok(goal));
            assert_eq!(editor.section_default_tab_spacing(reopened, 1), Ok(neighbor));
            assert_eq!(editor.paragraph_tabs(reopened, other), editor.paragraph_tabs(original, other));
            assert_eq!(editor.page_layout(reopened, 0..2).unwrap().pages[1], original_layout.pages[1]);
            assert!(editor.caret_rect(reopened, at).unwrap().x > original_x + 20.0);
            for paragraph in [first, other] {
                assert_eq!(editor.paragraph(reopened, paragraph), editor.paragraph(original, paragraph));
            }
            undo();
            assert_eq!(current().2, before.2);
            let undone = current();
            undo();
            assert_eq!(current(), undone);

            run(true, Some("6500"), Some(true));
            assert_eq!(current().2, goal);
            assert_eq!(std::fs::read(&records).unwrap(), published);
            undo();
            run(false, None, Some(true));
            assert_eq!(current().2, goal);
            assert_eq!(std::fs::read(&records).unwrap(), published);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            let run_remap = |approval: Option<bool>| {
                let mut steps = VecDeque::from([("저장된 반복 치환", 669)]);
                if let Some(allowed) = approval {
                    steps.push_back(("다른 구역에 기본 탭 기록 적용 확인", if allowed { IDOK.0 } else { IDCANCEL.0 } as usize));
                }
                run_macro_steps(&window, steps, None, true);
            };
            window.state.open_document_path(window.hwnd, source.clone());
            window.state.preview.borrow_mut().return_from_story(second);
            let remap_before = current();
            assert_eq!((remap_before.1, remap_before.2), (1, before.2));
            run_remap(Some(false));
            let (left, right) = MASTER_REVIEW.take().unwrap();
            assert!(left.contains("기록된 구역 1") && left.contains("현재 선택한 구역 2"));
            assert!(right.contains("현재 선택한 구역 2"));
            assert_eq!(current(), remap_before);

            run_remap(Some(true));
            assert_eq!(current().0.revision, remap_before.0.revision + 1);
            assert_eq!((current().1, current().2), (1, goal));
            let remap_output = scratch.path().join(format!("tabs-remapped.{ext}"));
            window.state.preview.borrow_mut().save_new_file(remap_output.clone()).unwrap();
            let mut verifier = jueony_editor_native::open();
            let saved = verifier.open_file(remap_output).unwrap();
            assert_eq!(verifier.section_default_tab_spacing(saved, 0), Ok(before.2));
            assert_eq!(verifier.section_default_tab_spacing(saved, 1), Ok(goal));
            assert_eq!(verifier.page_layout(saved, 0..2).unwrap().pages[0], original_layout.pages[0]);
            assert_eq!(verifier.paragraph_tabs(saved, first), editor.paragraph_tabs(original, first));
            for paragraph in [first, other] {
                assert_eq!(verifier.paragraph(saved, paragraph), editor.paragraph(original, paragraph));
            }
            undo();
            assert_eq!((current().1, current().2), (1, before.2));
            let undone = current();
            undo();
            assert_eq!(current(), undone);

            let mismatch = verifier.set_section_default_tab_spacing(saved, 1, PageLength(before.2.0 + 10)).unwrap();
            let mismatch_path = scratch.path().join(format!("tabs-remap-mismatch.{ext}"));
            verifier.save_new_file(mismatch, mismatch_path.clone()).unwrap();
            window.state.open_document_path(window.hwnd, mismatch_path);
            window.state.preview.borrow_mut().return_from_story(second);
            let mismatch_before = current();
            assert_ne!(mismatch_before.2, before.2);
            run_remap(None);
            assert_eq!(current(), mismatch_before);
            assert!(window.state.preview.borrow().notice().unwrap().contains("탭 간격"));
            assert_eq!(std::fs::read(&records).unwrap(), published);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
        }
        set_macro_test_input(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn section_line_numbers_macro_records_replays_and_rolls_back() {
    use jueony_editor_native::{LineNumberRestart, SectionLineNumbers, TextPosition, macro_replay::DocumentMacro,
        workspaces::{FolderRelativePath, WorkspaceMutations}};
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;

    on_test_desktop("SectionLineNumberMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records_dir = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "합성 줄 번호" }).unwrap() else { panic!("workspace creation") };
        let root = scratch.path().join("documents");
        std::fs::create_dir(&root).unwrap();
        workspaces.set_work_root(workspace, Some(&root)).unwrap();
        let workspace_root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
        let store = MacroStore::open(&records_dir).unwrap();
        let name = "a-lines";
        store.save(workspace, name, "old", "new").unwrap();
        let mut old = DocumentMacro::default();
        old.add_replacement("old", "new").unwrap();
        store.insert_recording(workspace, "z-legacy", &old).unwrap();
        let records = records_dir.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
        let original_records = std::fs::read(&records).unwrap();

        let window = Window::create().unwrap();
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let current = || window.state.preview.borrow().current_section_line_numbers().unwrap();
        let revision = || window.state.preview.borrow().page_with_version().unwrap().0;
        let run = |record: bool, input: Option<&str>, approval: Option<bool>| {
            set_macro_test_input(input);
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 670 } else { 671 })]);
            if input.is_some() { steps.push_back(("본문 줄 번호 (HWPX)", IDOK.0 as usize)); }
            if let Some(approve) = approval {
                steps.push_back(("구역 줄 번호 기록 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let other = Paragraph { section: 1, index: 0 };
        let authored = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "첫 구역둘째 구역",
        }).unwrap();
        let split = editor.insert_section_break(authored, TextPosition { paragraph: first, byte: "첫 구역".len() }).unwrap().version;
        let hwp = root.join("unsupported.hwp");
        let hwp_bytes = editor.encode_document(split, DocumentFormat::Hwp).unwrap();
        std::fs::write(&hwp, &hwp_bytes).unwrap();
        window.state.open_document_path(window.hwnd, hwp.clone());
        let initial = revision();
        run(true, None, None);
        assert_eq!(revision(), initial);
        assert_eq!(std::fs::read(hwp).unwrap(), hwp_bytes);

        let split = editor.open_document(&editor.encode_document(split, DocumentFormat::Hwpx).unwrap()).unwrap();
        let neighbor = SectionLineNumbers { enabled: true, start: 11, distance: 450, ..Default::default() };
        let seeded = editor.set_section_line_numbers(split, 1, neighbor).unwrap();
        let source = root.join("supported.hwpx");
        let bytes = editor.encode_document(seeded, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let original = editor.open_document(&bytes).unwrap();
        let pages = editor.page_layout(original, 0..2).unwrap();
        let setup = editor.section_page_setup(original, 0).unwrap();
        let neighbor_setup = editor.section_page_setup(original, 1).unwrap();
        window.state.open_document_path(window.hwnd, source.clone());
        let before = current();
        let settings = SectionLineNumbers { enabled: true, restart: LineNumberRestart::Page, start: 5, interval: 1, distance: 350 };
        let input = "1, 1, 5, 1, 350";
        run(true, Some(input), Some(false));
        run(true, Some("0, 2, 1, 1, 0"), None);
        assert_eq!(current(), before);

        let (fingerprint, first_selection) = {
            let view = window.state.preview.borrow();
            let fingerprint = view.view_source().unwrap().1;
            (fingerprint, view.capture_view_selection(fingerprint).unwrap())
        };
        let second = TextPosition { paragraph: other, byte: 0 };
        let second_selection = jueony_editor_native::view_preferences::StoredBodySelection::capture(
            fingerprint, second, second, |paragraph| editor.paragraph(original, paragraph).ok(),
        ).unwrap();
        let hwnd = window.hwnd;
        BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
            let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) };
            state.preview.borrow_mut().restore_view_selection(fingerprint, second_selection);
        })));
        run(true, Some(input), Some(true));
        assert_eq!(current().1, 1);
        assert_eq!(current().2, neighbor);
        window.state.preview.borrow_mut().restore_view_selection(fingerprint, first_selection);
        assert_eq!(current(), before);

        REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
        run(true, Some(input), Some(true));
        assert_eq!(current(), before);
        std::fs::remove_file(&source).unwrap();
        std::fs::rename(source.with_extension("original"), &source).unwrap();

        let mutations = WorkspaceMutations::for_workspace(workspace_root, &profiles, workspace).unwrap();
        mutations.protect_directory(&FolderRelativePath::root(), true).unwrap();
        run(true, Some(input), Some(true));
        assert_eq!(current(), before);
        mutations.protect_directory(&FolderRelativePath::root(), false).unwrap();

        let gate = records_dir.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
        let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
        run(true, Some(input), Some(true));
        drop(lock);
        assert_eq!(current(), before);
        assert_eq!(std::fs::read(&records).unwrap(), original_records);
        assert!(store.load_recording(workspace, name).unwrap().is_none());

        run(true, Some(input), Some(true));
        let actual = current();
        assert_eq!(actual.0.revision, before.0.revision + 1);
        assert_eq!(actual.2, settings);
        assert_eq!(store.load_recording(workspace, "z-legacy").unwrap(), Some(old));
        let published = std::fs::read(&records).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&published).unwrap()["schema"], 22);
        let output = scratch.path().join("lines-approved.hwpx");
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.section_line_numbers(reopened, 0), Ok(settings));
        assert_eq!(editor.section_line_numbers(reopened, 1), Ok(neighbor));
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(setup));
        assert_eq!(editor.section_page_setup(reopened, 1), Ok(neighbor_setup));
        for paragraph in [first, other] {
            assert_eq!(editor.paragraph(reopened, paragraph), editor.paragraph(original, paragraph));
        }
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.pages[1], pages.pages[1]);
        assert!(after.pages[0].text.iter().any(|run| run.text == "5"));
        let body: Vec<_> = after.pages[0].text.iter().filter(|run| run.text != "5").collect();
        assert_eq!(body, pages.pages[0].text.iter().collect::<Vec<_>>());
        window.state.preview.borrow_mut().restore_history(false);
        assert_eq!(current().2, before.2);
        let undone = current();
        window.state.preview.borrow_mut().restore_history(false);
        assert_eq!(current(), undone);
        run(true, Some(input), Some(true));
        assert_eq!(current().2, settings);
        window.state.preview.borrow_mut().restore_history(false);
        run(false, None, Some(true));
        assert_eq!(current().2, settings);
        assert_eq!(std::fs::read(&records).unwrap(), published);
        assert_eq!(std::fs::read(&source).unwrap(), bytes);

        let changed = editor.set_section_master_line(original, 0, Some("복합 바탕쪽")).unwrap();
        let complex = root.join("complex.hwpx");
        std::fs::write(&complex, editor.encode_document(changed, DocumentFormat::Hwpx).unwrap()).unwrap();
        window.state.open_document_path(window.hwnd, complex);
        let initial = revision();
        run(false, None, None);
        assert_eq!(revision(), initial);
        set_macro_test_input(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn fixed_columns_macro_replays_both_directions_and_formats() {
    use jueony_editor_native::{PageLength, TextPosition, macro_replay::DocumentMacro};
    use std::os::windows::fs::OpenOptionsExt;

    on_test_desktop("FixedColumnsMacro", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "별도 합성 업무" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&records).unwrap();
        let window = Window::create().unwrap();
        let current = || window.state.preview.borrow().body_insertion().unwrap();
        let columns = || window.state.preview.borrow().section_columns_at(current()).unwrap();
        let undo = || window.state.preview.borrow_mut().restore_history(false);
        let run = |record, approval| {
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 1511 } else { 1514 })]);
            if let Some(approve) = approval {
                steps.push_back(("구역 단 전환 기록 확인", if approve { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let mut editor = jueony_editor_native::open();
        let empty = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let second = Paragraph { section: 1, index: 0 };
        let text = "일반 본문 조판 ".repeat(30);
        let body = editor.replace_text(ReplaceText {
            version: empty, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: &format!("{text}다음 구역"),
        }).unwrap();
        let mut seed = editor.insert_section_break(body, TextPosition { paragraph: first, byte: text.len() }).unwrap().version;
        for index in 0..5 {
            let end = Paragraph { section: 1, index };
            let byte = editor.paragraph(seed, end).unwrap().len();
            seed = editor.insert_page_break(seed, TextPosition { paragraph: end, byte }).unwrap().version;
            seed = editor.replace_text(ReplaceText {
                version: seed,
                range: TextRange { paragraph: Paragraph { section: 1, index: index + 1 }, bytes: 0..0 },
                replacement: "보존할 뒤쪽 쪽의 원문",
            }).unwrap();
        }

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for from_two in [false, true] {
                let workspace_name = format!("{extension}-{from_two}");
                let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                    WorkspaceCommand::CreateWorkspace { name: &workspace_name }).unwrap() else { panic!("workspace") };
                let name = "a-columns";
                store.save(workspace, name, "old", "new").unwrap();
                let mut legacy = DocumentMacro::default();
                legacy.add_replacement("old", "new").unwrap();
                store.insert_recording(workspace, "z-legacy", &legacy).unwrap();
                let record_path = records.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
                let previous = std::fs::read(&record_path).unwrap();
                let seed_bytes = editor.encode_document(seed, format).unwrap();
                let input_version = editor.open_document(&seed_bytes).unwrap();
                let input_version = if from_two {
                    editor.set_section_columns(input_version, 0, 2, PageLength(1200)).unwrap()
                } else { input_version };
                let source = scratch.path().join(format!("source-{from_two}.{extension}"));
                let original_bytes = editor.encode_document(input_version, format).unwrap();
                std::fs::write(&source, &original_bytes).unwrap();
                let original = editor.open_document(&original_bytes).unwrap();
                let old_layout = editor.page_layout(original, 0..7).unwrap();
                assert_eq!(old_layout.total_pages, 7);
                let preserved_paper = editor.section_page_setup(original, 0).unwrap();
                window.state.open_document_path(window.hwnd, source.clone());
                let started = current();
                let original_columns = columns();
                let desired = if from_two { (1, PageLength(0)) } else { (2, PageLength(1200)) };

                run(true, Some(false));
                assert_eq!(current(), started);
                REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
                run(true, Some(true));
                assert_eq!(current(), started);
                std::fs::remove_file(&source).unwrap();
                std::fs::rename(source.with_extension("original"), &source).unwrap();

                let profile = profiles.clone();
                BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                    WorkspaceStore::open(&profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
                })));
                run(true, Some(true));
                assert_eq!(current(), started);
                workspaces = WorkspaceStore::open(&profiles).unwrap();
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

                let gate = records.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
                let blocker = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
                run(true, Some(true));
                drop(blocker);
                assert_eq!(current(), started);
                assert_eq!(std::fs::read(&record_path).unwrap(), previous);
                undo();
                assert_eq!(current(), started);

                run(true, Some(true));
                assert_eq!(current().0.revision, started.0.revision + 1);
                assert_eq!(columns(), desired);
                assert_eq!(store.load_recording(workspace, "z-legacy").unwrap(), Some(legacy));
                let published = std::fs::read(&record_path).unwrap();
                assert_eq!(serde_json::from_slice::<serde_json::Value>(&published).unwrap()["schema"], 23);
                let saved = scratch.path().join(format!("saved-{from_two}.{extension}"));
                window.state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let reopened = editor.open_file(saved).unwrap();
                assert_eq!(editor.section_columns(reopened, 0), Ok(desired));
                assert_eq!(editor.section_page_setup(reopened, 0), Ok(preserved_paper));
                assert_eq!(editor.paragraph(reopened, first), Ok(text.as_str()));
                assert_eq!(editor.paragraph(reopened, second), Ok("다음 구역"));
                let layout = editor.page_layout(reopened, 0..7).unwrap();
                assert_eq!(layout.total_pages, 7);
                assert_eq!(layout.pages[1..], old_layout.pages[1..]);
                assert_ne!(layout.pages[0].text, old_layout.pages[0].text);
                undo();
                assert_eq!(columns(), original_columns);
                let undone = current();
                undo();
                assert_eq!(current(), undone);
                run(false, Some(true));
                assert_eq!(columns(), desired);
                assert_eq!(std::fs::read(&record_path).unwrap(), published);
                assert_eq!(std::fs::read(&source).unwrap(), original_bytes);
            }
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn master_line_macro_replaces_existing_text_and_publishes_atomically() {
    exercise_master_line_recording::<false>("G088MasterLineRecord");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn master_line_macro_deletes_owned_text_and_publishes_atomically() {
    exercise_master_line_recording::<true>("G088MasterLineDelete");
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn g088_middle_section_master_line_macro_menu_round_trip() {
    use jueony_editor_native::{TextPosition, view_preferences::StoredBodySelection};

    on_test_desktop("G088MiddleMasterLine", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let store = MacroStore::open(&records).unwrap();
        let window = Window::create().unwrap();

        let before = "공통 바탕쪽";
        let after = "가운데 구역 새 바탕쪽";
        let style = rhwp_wrap::MasterPageText {
            text: before.into(),
            x: rhwp_wrap::PageLength(2340),
            y: rhwp_wrap::PageLength(3740),
            color: [34, 71, 104],
            font_size: 1400,
            bold: true,
        };
        let mut fixture = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
        let first = rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(rhwp_wrap::DocumentEdit::ReplaceText {
            range: rhwp_wrap::TextRange { paragraph: first, bytes: 0..0 },
            replacement: "앞 본문가운데 본문뒤 본문",
        }).unwrap();
        for (section, prefix) in [(0, "앞 본문"), (1, "가운데 본문")] {
            fixture.insert_section_break(rhwp_wrap::TextPosition {
                paragraph: rhwp_wrap::BodyParagraph { section, paragraph: 0 },
                byte: prefix.len(),
            }).unwrap();
        }
        for section in 0..3 {
            fixture.set_section_master_text(section, Some(&style)).unwrap();
        }

        let mut reader = jueony_editor_native::open();
        for (format, ext) in [
            (rhwp_wrap::DocumentFormat::Hwp, "hwp"),
            (rhwp_wrap::DocumentFormat::Hwpx, "hwpx"),
        ] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext },
            ).unwrap() else { panic!("workspace") };
            let root = scratch.path().join(ext);
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let name = "middle-master";
            store.save(workspace, name, "이전", "이후").unwrap();
            let source = root.join(format!("source.{ext}"));
            let bytes = fixture.encode(format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let original = reader.open_document(&bytes).unwrap();
            let layout = reader.page_layout(original, 0..3).unwrap();
            assert_eq!(layout.total_pages, 3);
            window.state.open_document_path(window.hwnd, source.clone());
            let fingerprint = window.state.preview.borrow().view_source().unwrap().1;
            let select = |section| {
                let position = TextPosition { paragraph: Paragraph { section, index: 0 }, byte: 0 };
                let selection = StoredBodySelection::capture(
                    fingerprint, position, position, |paragraph| reader.paragraph(original, paragraph).ok(),
                ).unwrap();
                window.state.preview.borrow_mut().restore_view_selection(fingerprint, selection);
            };
            let current = || window.state.preview.borrow().current_master_line().unwrap();
            select(1);
            let started = current();
            assert_eq!(started.0.1.paragraph.section, 1);
            set_macro_test_input(Some(after));
            run_macro_steps(&window, VecDeque::from([
                ("저장된 반복 치환", 1518),
                ("바탕쪽 새 문구 입력", IDOK.0 as usize),
                ("바탕쪽 문구 기록 확인", IDOK.0 as usize),
            ]), None, true);
            set_macro_test_input(None);
            assert_eq!(current().1.as_deref(), Some(after));
            let record_path = records.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let published = std::fs::read(&record_path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&published).unwrap()["schema"], 24);

            let undo = || window.state.preview.borrow_mut().restore_history(false);
            undo();
            assert_eq!(current().1.as_deref(), Some(before));
            for section in [0, 2] {
                select(section);
                let wrong = current();
                assert_eq!(wrong.0.1.paragraph.section, section);
                run_macro_steps(&window, VecDeque::from([("저장된 반복 치환", 1574)]), None, true);
                assert_eq!(current(), wrong);
            }
            select(1);
            let before_replay = current();
            for accepted in [false, true] {
                let button = if accepted { IDOK } else { IDCANCEL };
                run_macro_steps(&window, VecDeque::from([
                    ("저장된 반복 치환", 1574),
                    ("바탕쪽 문구 기록 확인", button.0 as usize),
                ]), None, true);
                if !accepted {
                    assert_eq!(current(), before_replay);
                }
            }
            assert_eq!(current().1.as_deref(), Some(after));
            let output = scratch.path().join(format!("replayed.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = std::fs::read(output).unwrap();
            let reopened = reader.open_document(&saved).unwrap();
            let reopened_layout = reader.page_layout(reopened, 0..3).unwrap();
            assert_eq!(reopened_layout.total_pages, 3);
            let wrapper = rhwp_wrap::open_document(&saved).unwrap();
            for section in 0..3 {
                let paragraph = Paragraph { section, index: 0 };
                assert_eq!(reader.paragraph(reopened, paragraph), reader.paragraph(original, paragraph));
                let expected = if section == 1 {
                    rhwp_wrap::MasterPageText { text: after.into(), ..style.clone() }
                } else {
                    assert_eq!(reopened_layout.pages[section], layout.pages[section]);
                    style.clone()
                };
                assert_eq!(wrapper.section_master_text(section), Ok(Some(expected)));
            }
            undo();
            assert_eq!(current().1.as_deref(), Some(before));
            let undone = current();
            undo();
            assert_eq!(current(), undone);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            assert_eq!(std::fs::read(&record_path).unwrap(), published);
        }
    });
}

fn exercise_master_line_recording<const DELETE: bool>(desktop: &'static str) {
    use jueony_editor_native::{TextPosition, workspaces::{FolderRelativePath, WorkspaceMutations}};
    use std::os::windows::fs::OpenOptionsExt;

    on_test_desktop(desktop, |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "별도 합성 업무" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&records).unwrap();
        let window = Window::create().unwrap();
        if DELETE { window.state.enable_document_tabs(window.hwnd).unwrap(); }
        let current = || window.state.preview.borrow().current_master_line().unwrap();
        let undo = || window.state.preview.borrow_mut().restore_history(false);
        let run = |record, text: Option<&str>, approval| {
            set_macro_test_input(text);
            let mut steps = VecDeque::from([("저장된 반복 치환", if record { 1518 } else { 1574 })]);
            if text.is_some() {
                steps.push_back(("바탕쪽 새 문구 입력", IDOK.0 as usize));
            }
            if let Some(accepted) = approval {
                let title = if DELETE { "바탕쪽 삭제 기록 확인" } else { "바탕쪽 문구 기록 확인" };
                steps.push_back((title, if accepted { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let before_text = "기존 바탕쪽";
        let after_text = "새 양쪽 바탕쪽";
        let input_text = if DELETE { "" } else { after_text };
        let expected_text = (!DELETE).then_some(after_text);
        let style = rhwp_wrap::MasterPageText {
            text: before_text.into(), x: rhwp_wrap::PageLength(2340), y: rhwp_wrap::PageLength(3740),
            color: [34, 71, 104], font_size: 1400, bold: true,
        };
        let mut fixture = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
        let body = rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(rhwp_wrap::DocumentEdit::ReplaceText {
            range: rhwp_wrap::TextRange { paragraph: body, bytes: 0..0 }, replacement: "첫 구역본문 다음 구역",
        }).unwrap();
        fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: body, byte: "첫 구역".len() }).unwrap();
        fixture.set_section_master_text(0, Some(&style)).unwrap();
        let mut editor = jueony_editor_native::open();
        for (format, wrap_format, ext) in [
            (DocumentFormat::Hwp, rhwp_wrap::DocumentFormat::Hwp, "hwp"),
            (DocumentFormat::Hwpx, rhwp_wrap::DocumentFormat::Hwpx, "hwpx"),
        ] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext }).unwrap() else { panic!("workspace") };
            let root = scratch.path().join(ext);
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let name = "a-master-text";
            store.save(workspace, name, "이전", "이후").unwrap();
            let mut legacy = jueony_editor_native::macro_replay::DocumentMacro::default();
            legacy.add_replacement("old", "new").unwrap();
            store.insert_recording(workspace, "z-legacy", &legacy).unwrap();
            let record_path = records.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let without_own = fixture.encode(wrap_format).unwrap();
            let mut owned = rhwp_wrap::open_document(&without_own).unwrap();
            owned.set_section_master_text(1, Some(&style)).unwrap();
            let bytes = owned.encode(wrap_format).unwrap();
            let previous_replacement = DELETE.then(|| {
                use jueony_editor_native::macro_replay::{DocumentMacro, MasterLineProposal};
                let mut copy = jueony_editor_native::open();
                let version = copy.open_document(&bytes).unwrap();
                MasterLineProposal::preview(&copy, version, 0, format, after_text.into()).unwrap().approve()
                    .apply(&mut copy, version, Some(|recipe: &DocumentMacro| {
                        store.insert_recording(workspace, "b-previous-replacement", recipe)
                    })).unwrap().unwrap();
                store.load_recording(workspace, "b-previous-replacement").unwrap().unwrap()
            });
            let previous = std::fs::read(&record_path).unwrap();
            let source = root.join(format!("master-source.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            let original = editor.open_document(&bytes).unwrap();
            let old_layout = editor.page_layout(original, 0..2).unwrap();
            assert_eq!(old_layout.total_pages, 2);
            window.state.open_document_path(window.hwnd, source.clone());
            let started = current();
            let (fingerprint, selection) = {
                let preview = window.state.preview.borrow();
                let fingerprint = preview.view_source().unwrap().1;
                (fingerprint, preview.capture_view_selection(fingerprint).unwrap())
            };
            let second = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
            let second_selection = jueony_editor_native::view_preferences::StoredBodySelection::capture(
                fingerprint, second, second, |paragraph| editor.paragraph(original, paragraph).ok(),
            ).unwrap();
            if DELETE {
                let twin = root.join(format!("other-tab.{ext}"));
                std::fs::write(&twin, &bytes).unwrap();
                let tab = window.state.active_document_tab();
                assert!(window.state.create_document_tab(window.hwnd, Some(twin.clone())));
                let twin_tab = window.state.active_document_tab();
                let twin_state = current();
                window.state.change_tab_during_test_prompt(window.hwnd);
                assert_eq!(window.state.active_document_tab(), tab);
                let owner = window.hwnd;
                BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                    let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                    state.change_tab_during_test_prompt(owner);
                })));
                run(true, Some(input_text), Some(true));
                assert_eq!(window.state.active_document_tab(), twin_tab);
                assert_eq!(current(), twin_state);
                assert_eq!(std::fs::read(&twin).unwrap(), bytes);
                window.state.close_active_tab(window.hwnd);
                assert_eq!(window.state.active_document_tab(), tab);
                assert_eq!(current(), started);
            }
            run(true, Some(before_text), None);
            run(true, Some(input_text), Some(false));
            assert_eq!(current(), started);
            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(true, Some(input_text), Some(true));
            assert_eq!(current(), started);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();
            let profile = profiles.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceStore::open(&profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
            })));
            run(true, Some(input_text), Some(true));
            assert_eq!(current(), started);
            workspaces = WorkspaceStore::open(&profiles).unwrap();
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            let workspace_root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap().clone();
            let (path, profile) = (workspace_root.clone(), profiles.clone());
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceMutations::for_workspace(&path, &profile, workspace).unwrap()
                    .protect_directory(&FolderRelativePath::root(), true).unwrap();
            })));
            run(true, Some(input_text), Some(true));
            assert_eq!(current(), started);
            WorkspaceMutations::for_workspace(&workspace_root, &profiles, workspace).unwrap()
                .protect_directory(&FolderRelativePath::root(), false).unwrap();

            let gate = records.join(format!("macro-definitions-{}.recordings.lock", workspace.get()));
            let blocker = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(gate).unwrap();
            run(true, Some(input_text), Some(true));
            drop(blocker);
            assert_eq!(current(), started);
            assert_eq!(std::fs::read(&record_path).unwrap(), previous);
            undo();
            assert_eq!(current(), started);
            run(true, Some(input_text), Some(true));
            assert_eq!(current().0.0.revision, started.0.0.revision + 1);
            assert_eq!(current().1.as_deref(), expected_text);
            assert_eq!(store.load_recording(workspace, "z-legacy").unwrap(), Some(legacy));
            if DELETE {
                assert_eq!(store.load_recording(workspace, "b-previous-replacement").unwrap(), previous_replacement);
            }
            let published = std::fs::read(&record_path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&published).unwrap()["schema"], if DELETE { 25 } else { 24 });
            let output = scratch.path().join(format!("master-approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved_bytes = std::fs::read(output).unwrap();
            let saved_wrapper = rhwp_wrap::open_document(&saved_bytes).unwrap();
            assert_eq!(saved_wrapper.section_master_text(0), Ok(expected_text.map(|text| rhwp_wrap::MasterPageText {
                text: text.into(), ..style.clone()
            })));
            assert_eq!(saved_wrapper.section_master_text(1), Ok(Some(style.clone())));
            let reopened = editor.open_document(&saved_bytes).unwrap();
            assert_eq!(editor.page_layout(reopened, 1..2).unwrap().pages[0], old_layout.pages[1]);
            for section in 0..2 {
                let p = Paragraph { section, index: 0 };
                assert_eq!(editor.paragraph(reopened, p), editor.paragraph(original, p));
            }
            undo();
            assert_eq!(current().1.as_deref(), Some(before_text));
            let undone = current();
            undo();
            assert_eq!(current(), undone);
            if DELETE {
                window.state.preview.borrow_mut().restore_history(true);
                assert_eq!(current().1, None);
                let redone = current();
                window.state.preview.borrow_mut().restore_history(true);
                assert_eq!(current(), redone);
                undo();
                assert_eq!(current().1.as_deref(), Some(before_text));
            }
            window.state.preview.borrow_mut().restore_view_selection(fingerprint, second_selection);
            assert_eq!(current().0.1.paragraph.section, 1);
            run(false, None, None);
            assert_eq!(current().0.1.paragraph.section, 1);
            assert_eq!(current().1.as_deref(), Some(before_text));
            window.state.preview.borrow_mut().restore_view_selection(fingerprint, selection);
            run(false, None, Some(false));
            assert_eq!(current().1.as_deref(), Some(before_text));
            run(false, None, Some(true));
            assert_eq!(current().1.as_deref(), expected_text);
            assert_eq!(std::fs::read(&record_path).unwrap(), published);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);

            let inherited_path = root.join(format!("without-own-master.{ext}"));
            std::fs::write(&inherited_path, &without_own).unwrap();
            window.state.open_document_path(window.hwnd, inherited_path.clone());
            let fingerprint = window.state.preview.borrow().view_source().unwrap().1;
            let selected = jueony_editor_native::view_preferences::StoredBodySelection::capture(
                fingerprint, second, second, |paragraph| editor.paragraph(original, paragraph).ok(),
            ).unwrap();
            window.state.preview.borrow_mut().restore_view_selection(fingerprint, selected);
            let inherited = current();
            assert_eq!(inherited.0.1.paragraph.section, 1);
            assert_eq!(inherited.1, None);
            run(true, None, None);
            assert_eq!(current(), inherited);
            assert_eq!(std::fs::read(inherited_path).unwrap(), without_own);

            if format == DocumentFormat::Hwpx {
                let inherited_bytes = inherited_even_master_fixture(&bytes, before_text);
                let inherited_version = editor.open_document(&inherited_bytes).unwrap();
                let page = editor.page_layout(inherited_version, 1..2).unwrap().pages.remove(0);
                assert!(page.text.iter().any(|run| run.text == before_text));
                assert!(!page.text.iter().any(|run| run.text == "홀수 전용"));
                let parity_path = root.join("inherited-even.hwpx");
                std::fs::write(&parity_path, &inherited_bytes).unwrap();
                window.state.open_document_path(window.hwnd, parity_path.clone());
                if DELETE {
                    let before = current();
                    assert_eq!(before.0.1.paragraph.section, 0);
                    run(true, Some(input_text), None);
                    assert_eq!(current(), before);
                    assert_eq!(std::fs::read(&parity_path).unwrap(), inherited_bytes);
                }
                let fingerprint = window.state.preview.borrow().view_source().unwrap().1;
                let selected = jueony_editor_native::view_preferences::StoredBodySelection::capture(
                    fingerprint, second, second, |paragraph| editor.paragraph(inherited_version, paragraph).ok(),
                ).unwrap();
                window.state.preview.borrow_mut().restore_view_selection(fingerprint, selected);
                let at = window.state.preview.borrow().body_insertion().unwrap();
                assert_eq!(at.1.paragraph.section, 1);
                assert!(window.state.preview.borrow().current_master_line().is_err());
                run(true, None, None);
                assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), at);
                assert_eq!(std::fs::read(parity_path).unwrap(), inherited_bytes);
            }

            owned.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
                text: "첫 줄\n둘째 줄".into(), ..style.clone()
            })).unwrap();
            let complex_path = root.join(format!("complex.{ext}"));
            let complex = owned.encode(wrap_format).unwrap();
            std::fs::write(&complex_path, &complex).unwrap();
            window.state.open_document_path(window.hwnd, complex_path.clone());
            let version = window.state.preview.borrow().body_insertion().unwrap();
            assert!(window.state.preview.borrow().current_master_line().is_err());
            run(false, None, None);
            assert_eq!(window.state.preview.borrow().body_insertion().unwrap(), version);
            assert_eq!(std::fs::read(complex_path).unwrap(), complex);
            assert_eq!(std::fs::read(&record_path).unwrap(), published);

            let wrong_format = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            let recipe = store.load_recording(workspace, name).unwrap().unwrap();
            assert!(recipe.preview_recorded_master_line_edit(&editor, original, 0, wrong_format).is_err());
            if DELETE {
                assert!(recipe.preview_recorded_master_line(&editor, original, 0, format).is_err());
            }
            let mut changed = rhwp_wrap::open_document(&bytes).unwrap();
            changed.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
                x: rhwp_wrap::PageLength(2600), ..style.clone()
            })).unwrap();
            let changed = editor.open_document(&changed.encode(wrap_format).unwrap()).unwrap();
            assert!(recipe.preview_recorded_master_line_edit(&editor, changed, 0, format).is_err());
        }
        set_macro_test_input(None);
    });
}

pub(super) fn inherited_even_master_fixture(bytes: &[u8], before_text: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut updated = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/masterpage1.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            assert!(xml.contains(r#"type="BOTH""#));
            let odd = xml.replacen(r#"type="BOTH""#, r#"type="ODD""#, 1).replace(before_text, "홀수 전용");
            output.write_all(odd.as_bytes()).unwrap();
            updated = true;
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    assert!(updated);
    output.finish().unwrap().into_inner()
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn fixed_columns_macro_remaps_only_after_local_approval() {
    use jueony_editor_native::{PageLength, TextPosition, macro_replay::SectionColumnsProposal,
        view_preferences::StoredBodySelection, workspaces::{FolderRelativePath, WorkspaceMutations}};

    on_test_desktop("G088ColumnRemap", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let WorkspaceChange::WorkspaceCreated(other_workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "별도 합성 업무" }).unwrap() else { panic!("workspace") };
        let store = MacroStore::open(&records).unwrap();
        let window = Window::create().unwrap();
        let run = |approval| {
            let mut steps = VecDeque::from([("저장된 반복 치환", 1514)]);
            if let Some(accepted) = approval {
                steps.push_back(("다른 구역에 단 기록 적용 확인", if accepted { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let current = || window.state.preview.borrow().body_insertion().unwrap();
        let columns = || window.state.preview.borrow().section_columns_at(current()).unwrap();
        let undo = || window.state.preview.borrow_mut().restore_history(false);
        let [first, target, neighbor] = [0, 1, 2].map(|section| Paragraph { section, index: 0 });
        let point = |paragraph, byte| TextPosition { paragraph, byte };
        let text = "현재 선택한 구역의 조판 예시 ".repeat(26);
        let mut editor = jueony_editor_native::open();
        let empty = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: empty, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: &format!("기록 구역{text}이웃 구역"),
        }).unwrap();
        let split = editor.insert_section_break(body, point(first, "기록 구역".len())).unwrap().version;
        let seed = editor.insert_section_break(split, point(target, text.len())).unwrap().version;

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext }).unwrap() else { panic!("workspace") };
            let root = scratch.path().join(ext);
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let name = "a-fixed-section";
            store.save(workspace, name, "이전", "이후").unwrap();
            let bytes = editor.encode_document(seed, format).unwrap();
            let source = root.join(format!("remap-source.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            let mut recorder = jueony_editor_native::open();
            let version = recorder.open_document(&bytes).unwrap();
            SectionColumnsProposal::preview(&recorder, version, 0, format).unwrap().approve()
                .record(&mut recorder, version, |recipe| store.insert_recording(workspace, name, recipe))
                .unwrap().unwrap();
            let stored = store.load_recording(workspace, name).unwrap().unwrap();
            let record_path = records.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let recorded = std::fs::read(&record_path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&recorded).unwrap()["schema"], 23);
            let before = editor.open_document(&bytes).unwrap();
            let old_layout = editor.page_layout(before, 0..3).unwrap();
            assert_eq!(old_layout.total_pages, 3);
            assert!(stored.preview_recorded_section_columns(&editor, before, 1, format).is_err());
            let other_format = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            assert!(stored.preview_section_columns_at_selected_section(&editor, before, 1, other_format).is_err());

            window.state.open_document_path(window.hwnd, source.clone());
            let fingerprint = window.state.preview.borrow().view_source().unwrap().1;
            let selection = |a, b| StoredBodySelection::capture(
                fingerprint, a, b, |paragraph| editor.paragraph(before, paragraph).ok(),
            ).unwrap();
            let target_position = point(target, 0);
            let selected = selection(target_position, target_position);
            let other = selection(point(neighbor, 0), point(neighbor, 0));
            let select = |selection| window.state.preview.borrow_mut().restore_view_selection(fingerprint, selection);
            select(selection(target_position, point(target, "현재".len())));
            run(None);
            assert!(window.state.preview.borrow().body_insertion().is_err());
            select(selected);
            let started = current();
            assert_eq!(started.1, target_position);
            run(Some(false));
            assert_eq!(current(), started);
            let (prior, next) = MASTER_REVIEW.take().unwrap();
            assert!(prior.contains("기록된 구역 1") && prior.contains("현재 선택한 구역 2") && prior.contains("간격 0"));
            assert!(next.contains("현재 선택한 구역 2") && next.contains("간격 1200"));

            let owner = window.hwnd;
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
                state.preview.borrow_mut().restore_view_selection(fingerprint, other);
            })));
            run(Some(true));
            assert_eq!(current().1.paragraph, neighbor);
            assert_eq!(current().0, started.0);
            select(selected);
            REPLACE_TWO_LINE_SOURCE.set(Some(source.clone()));
            run(Some(true));
            assert_eq!(current(), started);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(source.with_extension("original"), &source).unwrap();

            let profile = profiles.clone();
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceStore::open(&profile).unwrap().apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
            })));
            run(Some(true));
            assert_eq!(current(), started);
            workspaces = WorkspaceStore::open(&profiles).unwrap();
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            let dir = workspaces.state().workspace(workspace).unwrap().work_root().unwrap().clone();
            let (locked, profile) = (dir.clone(), profiles.clone());
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceMutations::for_workspace(&locked, &profile, workspace).unwrap()
                    .protect_directory(&FolderRelativePath::root(), true).unwrap();
            })));
            run(Some(true));
            assert_eq!(current(), started);
            WorkspaceMutations::for_workspace(&dir, &profiles, workspace).unwrap()
                .protect_directory(&FolderRelativePath::root(), false).unwrap();

            undo();
            assert_eq!(current(), started);
            run(Some(true));
            assert_eq!(current().0.revision, started.0.revision + 1);
            assert_eq!(columns(), (2, PageLength(1200)));
            assert_eq!(std::fs::read(&record_path).unwrap(), recorded);
            let applied = current();
            run(None);
            assert_eq!(current(), applied);
            let saved = scratch.path().join(format!("remap-approved.{ext}"));
            window.state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
            let reopened = recorder.open_file(saved).unwrap();
            let layout = recorder.page_layout(reopened, 0..3).unwrap();
            assert_eq!(layout.total_pages, 3);
            assert_eq!(layout.pages[0], old_layout.pages[0]);
            assert_eq!(layout.pages[2], old_layout.pages[2]);
            assert_ne!(layout.pages[1].text, old_layout.pages[1].text);
            assert_eq!(recorder.section_columns(reopened, 1), Ok((2, PageLength(1200))));
            for paragraph in [first, target, neighbor] {
                assert_eq!(recorder.paragraph(reopened, paragraph), editor.paragraph(before, paragraph));
            }
            undo();
            assert_eq!(columns(), (1, PageLength(0)));
            let undone = current();
            undo();
            assert_eq!(current(), undone);
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            assert_eq!(store.load_recording(workspace, name).unwrap(), Some(stored));
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn master_line_institution_slot_is_local_and_preserves_fixed_recording() {
    use jueony_editor_native::{TextPosition, macro_replay::{DocumentMacro, MasterLineProposal},
        workspaces::{FolderRelativePath, WorkspaceMutations}};
    on_test_desktop("G088MasterLineInstitution", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profiles = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let records = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&profiles).unwrap();
        let store = MacroStore::open(&records).unwrap();
        let window = Window::create().unwrap();
        let current = || window.state.preview.borrow().current_master_line().unwrap();
        let run = |value: &str, approved: Option<bool>| {
            set_macro_test_input(Some(value));
            let mut steps = VecDeque::from([("저장된 반복 치환", 1643), ("바탕쪽 기관 값 입력", IDOK.0 as usize)]);
            if let Some(accepted) = approved {
                steps.push_back(("바탕쪽 문구 기록 확인", if accepted { IDOK.0 } else { IDCANCEL.0 } as usize));
            }
            run_macro_steps(&window, steps, None, true);
        };
        let mut editor = jueony_editor_native::open();
        let first = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let content = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "첫 본문다음 본문",
        }).unwrap();
        let seed = editor.insert_section_break(content, TextPosition { paragraph: first, byte: "첫 본문".len() }).unwrap().version;
        let seed = editor.set_section_master_line(seed, 0, Some("이전 바탕쪽")).unwrap();
        let seed = editor.set_section_master_line(seed, 1, Some("이웃 바탕쪽")).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: ext }).unwrap() else { panic!("workspace") };
            let root = scratch.path().join(ext);
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let source = root.join(format!("institution-source.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let old = editor.open_document(&bytes).unwrap();
            let layout = editor.page_layout(old, 0..2).unwrap();
            let name = "기관식";
            store.save(workspace, name, "이전", "이후").unwrap();
            let mut recorder = jueony_editor_native::open();
            let version = recorder.open_document(&bytes).unwrap();
            let literal = "발행 기관 {{기관}}";
            MasterLineProposal::preview(&recorder, version, 0, format, literal.into()).unwrap().approve()
                .apply(&mut recorder, version, Some(|recipe: &DocumentMacro| store.insert_recording(workspace, name, recipe)))
                .unwrap().unwrap();
            let recipe = store.load_recording(workspace, name).unwrap().unwrap();
            assert_eq!(recipe.preview_recorded_master_line(&editor, old, 0, format).unwrap().review().1, Some(literal));
            let path = records.join(format!("macro-definitions-{}.recordings.json", workspace.get()));
            let original_record = std::fs::read(&path).unwrap();
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&original_record).unwrap()["schema"], 24);
            for invalid in ["", " ", "기관\n값", "다른 {{기관}}", "${other}", &"가".repeat(4001)] {
                assert!(recipe.preview_master_line_with_institution(&editor, old, 0, format, invalid).is_err());
            }
            let other = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            assert!(recipe.preview_master_line_with_institution(&editor, old, 0, other, "새길").is_err());

            window.state.open_document_path(window.hwnd, source.clone());
            let before = current();
            run("", None);
            run("{{다른}}", None);
            run("새길", Some(false));
            assert_eq!(current(), before);
            let review = MASTER_REVIEW.take().unwrap().1;
            assert!(review.contains("구역 1") && review.contains("발행 기관 새길"));
            let workspace_root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap().clone();
            let (dir, profile) = (workspace_root.clone(), profiles.clone());
            BEFORE_SECTION_RECORD_APPROVAL.set(Some(Box::new(move || {
                WorkspaceMutations::for_workspace(&dir, &profile, workspace).unwrap()
                    .protect_directory(&FolderRelativePath::root(), true).unwrap();
            })));
            run("새길", Some(true));
            assert_eq!(current(), before);
            WorkspaceMutations::for_workspace(&workspace_root, &profiles, workspace).unwrap()
                .protect_directory(&FolderRelativePath::root(), false).unwrap();
            run("새길", Some(true));
            assert_eq!(current().1.as_deref(), Some("발행 기관 새길"));
            let output = scratch.path().join(format!("institution-copy.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = recorder.open_file(output).unwrap();
            assert_eq!(recorder.section_master_line(reopened, 0).unwrap().as_deref(), Some("발행 기관 새길"));
            assert_eq!(recorder.page_layout(reopened, 1..2).unwrap().pages[0], layout.pages[1]);
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current().1, before.1);
            let undone = current();
            window.state.preview.borrow_mut().restore_history(false);
            assert_eq!(current(), undone);
            assert_eq!(std::fs::read(path).unwrap(), original_record);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
        set_macro_test_input(None);
    });
}
