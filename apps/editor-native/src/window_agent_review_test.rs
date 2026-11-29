use super::*;
use crate::model_dialog::{DOCUMENT_CHANGE_AFTER_LABEL, DOCUMENT_CHANGE_BEFORE_LABEL, TEST_DOCUMENT_CHANGE_WORK_AREA};
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetWindow, GetWindowTextLengthW, GetWindowTextW,
    IDOK, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

#[derive(Clone, Copy, Debug)]
enum Scenario { Escape, Close, Long, Stale, Blocked, SourceChanged, Apply, OwnerClose }

thread_local! {
    static DRIVER: Cell<Option<(Scenario, u16)>> = const { Cell::new(None) };
    static SENT: Cell<bool> = const { Cell::new(false) };
    static COMPARED: Cell<bool> = const { Cell::new(false) };
    static FITTED: Cell<bool> = const { Cell::new(false) };
}

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn a033_win32_cell_width_approval() {
    exercise_a033_cell_review(false);
}

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn a033_win32_cell_padding_approval() {
    exercise_a033_cell_review(true);
}

fn exercise_a033_cell_review(padding: bool) {
    use jueony_editor_native::{CellParagraph, CellTextRange, PageLength, ReplaceCellText};
    const UNITS: [i16; 4] = [283, 567, 850, 1134];
    thread_local! {
        static DISPLAY: Cell<bool> = const { Cell::new(false) };
        static NAME: Cell<&'static str> = const { Cell::new("") };
        static MARGINS: Cell<Option<[i16; 4]>> = const { Cell::new(None) };
    }
    unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        let field = |child| unsafe {
            let mut value = [0u16; 256];
            let size = GetWindowTextW(child, &mut value);
            String::from_utf16_lossy(&value[..size as usize])
        };
        let (Ok(before), Ok(after)) = (unsafe { GetDlgItem(Some(dialog), 108) }, unsafe { GetDlgItem(Some(dialog), 109) }) else { return };
        let (before, after) = (field(before), field(after));
        let name = NAME.get();
        let (old, new, title) = match MARGINS.get() {
            Some([left, right, top, bottom]) => (
                format!("왼쪽 {left} · 오른쪽 {right} · 위 {top} · 아래 {bottom} (HWPUNIT)"),
                "왼쪽 283 · 오른쪽 567 · 위 850 · 아래 1134 (HWPUNIT)", "AI 셀 안 여백 변경 확인",
            ),
            None => ("42.333 mm".into(), "44.097 mm", "AI 열 너비 변경 확인"),
        };
        DISPLAY.set(field(dialog) == title
            && before.lines().next() == Some(name) && before.contains("1행 1열") && before.contains(&old)
            && after.lines().next() == Some(name) && after.contains("1행 1열") && after.contains(new));
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            let state = &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState);
            if timer == 802 {
                let mut preview = state.preview.borrow_mut();
                let bounds = preview.page().unwrap().text.iter().find(|run| run.text == "이웃").unwrap().bounds;
                let _ = preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            } else if timer == 803 {
                let (target, (_, height)) = state.preview.borrow().table_cell_size_target().unwrap();
                state.preview.borrow_mut().apply_table_cell_size(target, (PageLength(12100), height)).unwrap();
            }
            let id = if timer == 801 { 2 } else { 1 };
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(id)), None);
        }
    }
    fn width(desktop: usize) { on_desktop(desktop, false); }
    fn padding_run(desktop: usize) { on_desktop(desktop, true); }
    if padding {
        on_test_desktop("A033CellPadding", padding_run);
    } else {
        on_test_desktop("A033CellWidth", width);
    }
    fn on_desktop(desktop: usize, padding: bool) {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let anchor = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let mut seed = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 },
            2, 2, PageLength(24000)).unwrap().version;
        let table = editor.tables(seed, anchor).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        for (paragraph, replacement) in [(cell, "한😀"), (neighbor, "이웃")] {
            seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            NAME.set(if ext == "hwp" { "input.hwp" } else { "input.hwpx" });
            let input = dir.path().join(format!("input.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(owner, input.clone());
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let start = stamp();
            super::click_table_cell(&window, 0, 0, false);
            let before = editor.open_document(&bytes).unwrap();
            if padding {
                if format == DocumentFormat::Hwp {
                    state.review_local_cell_padding(owner, UNITS);
                    assert_eq!(stamp(), start);
                    assert_eq!(state.preview.borrow().notice(), Some("이 본문 위치는 제안한 편집을 지원하지 않습니다."));
                    command(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), start);
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                    continue;
                }
                MARGINS.set(Some(editor.table_cell_padding(before, cell).unwrap().table_default));
                for invalid in [[-1, 0, 0, 0], [6000, 6000, 0, 0], [0, 0, 0, 28347]] {
                    state.review_local_cell_padding(owner, invalid);
                    assert_eq!(stamp(), start);
                }
            } else {
                for invalid in ["1,5", "0.001", "10000"] {
                    state.review_local_cell_width(owner, invalid);
                    assert_eq!(stamp(), start);
                }
            }
            for timer in [801, 802, 803, 804] {
                super::click_table_cell(&window, 0, 0, false);
                DISPLAY.set(false);
                let prior = stamp();
                assert_ne!(unsafe { SetTimer(Some(owner), timer, 25, Some(respond)) }, 0);
                if padding {
                    state.review_local_cell_padding(owner, UNITS);
                } else {
                    state.review_local_cell_width(owner, "44.097");
                }
                assert!(DISPLAY.get());
                if timer == 803 {
                    assert_eq!(stamp().revision, prior.revision + 1);
                    assert_eq!(state.preview.borrow().table_cell_size_target().unwrap().1.0, PageLength(12100));
                    assert_eq!(state.preview.borrow().notice(), Some("검토하던 셀 또는 문서가 바뀌었습니다."));
                    command(owner, MenuCommand::Undo);
                } else if timer != 804 {
                    assert_eq!(stamp(), prior);
                    let expected = match (timer, padding) {
                        (801, true) => "셀 안 여백 변경을 취소했습니다.",
                        (801, false) => "열 너비 변경을 취소했습니다.",
                        _ => "검토하던 셀 또는 문서가 바뀌었습니다.",
                    };
                    assert_eq!(state.preview.borrow().notice(), Some(expected));
                } else {
                    assert_eq!(stamp().revision, prior.revision + 1);
                }
            }
            let output = dir.path().join(format!("copy.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            for row in 0..2 {
                for column in 0..2 {
                    let cell = CellParagraph { row, column, ..cell };
                    let old = editor.table_cell_size(before, cell).unwrap();
                    let new = editor.table_cell_size(saved, cell).unwrap();
                    assert_eq!(new.1, old.1);
                    assert_eq!(new.0, if !padding && column == 0 { PageLength(12500) } else { old.0 });
                    if padding {
                        let mut expected = editor.table_cell_padding(before, cell).unwrap();
                        if (row, column) == (0, 0) {
                            expected.custom = true;
                            expected.stored = UNITS;
                        }
                        assert_eq!(editor.table_cell_padding(saved, cell).unwrap(), expected);
                    }
                    assert_eq!(editor.cell_paragraph(before, cell), editor.cell_paragraph(saved, cell));
                }
            }
            command(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &editor.page_layout(before, 0..1).unwrap().pages[0]);
            let undone = stamp();
            command(owner, MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_agent_review_queue_integration() {
    const CASE: &str = "JUEONY_TEST_AGENT_REVIEW_QUEUE_CASE";
    const SCENARIOS: [Scenario; 8] = [
        Scenario::Escape, Scenario::Close, Scenario::Long, Scenario::Stale,
        Scenario::Blocked, Scenario::SourceChanged, Scenario::Apply, Scenario::OwnerClose,
    ];
    const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
    if std::env::var_os(CASE).is_none() {
        // An owner close posts WM_QUIT. Keep each scenario's modal pump, thread and windows
        // in a separate process so queued Win32 state cannot reach the next scenario.
        let exe = std::env::current_exe().unwrap();
        for (format_index, (_, ext)) in FORMATS.into_iter().enumerate() {
            for (scenario_index, scenario) in SCENARIOS.into_iter().enumerate() {
                let id = format_index * SCENARIOS.len() + scenario_index;
                let status = std::process::Command::new(&exe)
                    .args(["--ignored", "native_agent_review_queue_integration", "--nocapture", "--test-threads=1"])
                    .env(CASE, id.to_string())
                    .status().unwrap();
                assert!(status.success(), "{ext}/{scenario:?}: isolated process {status}");
            }
        }
        return;
    }
    on_test_desktop("AgentReviewQueue", |_| {
        let id = std::env::var(CASE).unwrap().parse::<usize>().unwrap();
        let (format, extension) = FORMATS[id / SCENARIOS.len()];
        let scenario = SCENARIOS[id % SCENARIOS.len()];
        exercise(scenario, format, extension);
        println!("{extension}/{scenario:?}: verified");
    });
}

fn exercise(scenario: Scenario, format: DocumentFormat, extension: &str) {
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("agent.{extension}"));
    let paragraph = Paragraph { section: 0, index: 0 };
    let mut editor = jueony_editor_native::open();
    let empty = editor.create_document().unwrap();
    let authored = editor.replace_text(ReplaceText {
        version: empty, range: TextRange { paragraph, bytes: 0..0 }, replacement: "ABCD",
    }).unwrap();
    let original = editor.encode_document(authored, format).unwrap();
    std::fs::write(&input, &original).unwrap();
    state.open_document_path(owner, input.clone());
    for _ in 0..4 {
        state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, true);
    }
    let ranges = vec![TextRange { paragraph, bytes: 0..2 }, TextRange { paragraph, bytes: 2..4 }];
    if matches!(scenario, Scenario::Escape) {
        let stale = state.preview.borrow().capture_agent_tool_review(Some(ranges.clone())).unwrap();
        state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false);
        state.review_agent_tools(owner, stale, vec![AgentToolCall {
            id: "stale".into(), name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "표시되면 안 되는 값".into(),
        }]);
        assert_eq!(state.preview.borrow().notice(), Some("응답을 기다리는 동안 선택 범위가 바뀌어 이 제안을 표시할 수 없습니다."));
        assert!(!state.model_session.has_review());
        for _ in 0..4 {
            state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, true);
        }
        for (name, slot, replacement, expected) in [
            ("unsupported_command", 0, "지원하지 않는 변경".to_owned(), "AI 응답에 유효하지 않은 도구 요청이 있습니다."),
            (REPLACE_BODY_TOOL, 0, "AB".to_owned(), "변경 전과 변경 후가 같습니다."),
            (REPLACE_BODY_TOOL, 2, "비허용 응답의 내용".to_owned(), "요청한 도구 대상이 검토 범위를 벗어났습니다."),
            (REPLACE_BODY_TOOL, 0, "x".repeat(2 * 1024 * 1024), "입력 내용을 대화상자에서 확인할 수 없습니다."),
        ] {
            let review = state.preview.borrow().capture_agent_tool_review(Some(ranges.clone())).unwrap();
            let version = review.version();
            state.review_agent_tools(owner, review, vec![AgentToolCall {
                id: "synthetic".into(), name: name.into(), slot, replacement,
            }]);
            assert!(!state.model_session.has_review());
            assert_eq!(state.preview.borrow().notice(), Some(expected));
            assert!(state.preview.borrow().is_current_version(version));
            command(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(&input).unwrap(), original);
            let mut event = MSG::default();
            assert!(!unsafe { PeekMessageW(&mut event, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
        }
    }
    let review = state.preview.borrow().capture_agent_tool_review(Some(ranges)).unwrap();
    let version = review.version();
    let field = unsafe {
        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!("Focus target"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP, 8, 8, 140, 22, Some(owner), None, Some(window.instance), None).unwrap()
    };
    unsafe {
        let _ = SetActiveWindow(owner);
        let _ = SetFocus(Some(field));
        assert_eq!(GetFocus(), field);
    }
    DRIVER.set(Some((scenario, 0)));
    SENT.set(false);
    COMPARED.set(false);
    FITTED.set(false);
    let work_area = matches!(scenario, Scenario::Escape | Scenario::Long | Scenario::Apply)
        .then(|| constrained_change_review_area(owner, matches!(scenario, Scenario::Long)));
    let previous_area = TEST_DOCUMENT_CHANGE_WORK_AREA.replace(work_area);
    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive)) }, 0);
    // This is the same response entry point used by the Rewrite menu after the model job finishes.
    let first = if matches!(scenario, Scenario::Long) { "가".repeat(10_000) + "끝" } else { "한글".into() };
    let second = if matches!(scenario, Scenario::Escape) { "CD" } else { "변경" };
    state.review_agent_tools(owner, review, [first, second.into()].into_iter().enumerate().map(|(slot, replacement)| AgentToolCall {
        id: format!("synthetic_{slot}"), name: REPLACE_BODY_TOOL.into(), slot, replacement,
    }).collect());
    TEST_DOCUMENT_CHANGE_WORK_AREA.set(previous_area);
    let _ = unsafe { KillTimer(Some(owner), 127) };
    assert!(SENT.get(), "{scenario:?}: no modal action was delivered");
    assert!(COMPARED.get(), "{scenario:?}: modal clipped or displayed incorrect comparison details");
    assert!(work_area.is_none() || FITTED.get(), "{scenario:?}: change approval controls did not fit {work_area:?}");
    assert!(unsafe { IsWindowEnabled(owner) }.as_bool());
    assert_eq!(unsafe { GetFocus() }, field, "{scenario:?}: previous focus was not restored");
    assert!(state.preview.borrow().is_current_version(version));

    let mut event = MSG::default();
    let posted = unsafe { PeekMessageW(&mut event, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    let confirmed = matches!(scenario, Scenario::Stale | Scenario::Blocked | Scenario::SourceChanged | Scenario::Apply | Scenario::OwnerClose);
    assert_eq!(posted, confirmed);
    assert_eq!(state.model_session.has_review(), confirmed);
    let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
    match scenario {
        Scenario::Escape | Scenario::Close | Scenario::Long => {
            assert_eq!(state.preview.borrow().notice(), Some("AI 제안 적용을 취소했습니다."));
            command(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(text(), "ABCD");
            assert_eq!(std::fs::read(&input).unwrap(), original);
        }
        Scenario::Stale => {
            // A manual Windows character message is processed before the deferred reply.
            unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))) };
            assert_eq!(text(), "X");
            unsafe { DispatchMessageW(&event) };
            assert_eq!(text(), "X");
            assert!(!state.model_session.has_review());
            command(owner, MenuCommand::Undo);
            assert_eq!(text(), "ABCD");
        }
        Scenario::Blocked => {
            state.file_prompt.set(true);
            unsafe { DispatchMessageW(&event) };
            state.file_prompt.set(false);
            assert_eq!(state.preview.borrow().notice(), Some("열린 대화상자나 한글 입력 조합 때문에 AI 제안 적용을 취소했습니다."));
            assert!(!state.model_session.has_review());
            unsafe { DispatchMessageW(&event) };
            assert_eq!(text(), "ABCD");
            assert!(state.preview.borrow().is_current_version(version));
        }
        Scenario::SourceChanged => {
            let external = editor.replace_text(ReplaceText {
                version: authored, range: TextRange { paragraph, bytes: 0..4 }, replacement: "외부 편집",
            }).unwrap();
            let replacement = editor.encode_document(external, format).unwrap();
            std::fs::write(&input, &replacement).unwrap();
            unsafe { DispatchMessageW(&event) };
            assert_eq!(state.preview.borrow().notice(),
                Some("디스크의 원본 파일이 바뀌었습니다. 다시 연 뒤 변경을 검토하세요."));
            assert!(!state.model_session.has_review());
            command(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(text(), "ABCD");
            assert_eq!(std::fs::read(&input).unwrap(), replacement);
        }
        Scenario::Apply => {
            unsafe { SendMessageW(owner, AGENT_APPLY_MESSAGE, Some(WPARAM(event.wParam.0 - 1)), None) };
            assert_eq!(text(), "ABCD");
            assert!(state.model_session.has_review());
            unsafe { DispatchMessageW(&event) };
            assert_eq!(text(), "한글변경");
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().version.revision, version.revision + 1);
            unsafe { DispatchMessageW(&event) };
            command(owner, MenuCommand::Undo);
            assert_eq!(text(), "ABCD");
            assert!(!state.model_session.has_review());
            command(owner, MenuCommand::Undo);
            assert_eq!(text(), "ABCD");
        }
        Scenario::OwnerClose => {
            // Put the event back on the real queue and close the owner before it can execute.
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), event.message, event.wParam, event.lParam).unwrap();
                SendMessageW(owner, WM_CLOSE, None, None);
            }
            assert!(!unsafe { IsWindow(Some(owner)) }.as_bool());
            assert!(!state.model_session.has_review());
            assert_eq!(text(), "ABCD");
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    }
}

fn constrained_change_review_area(owner: HWND, narrow: bool) -> RECT {
    use windows::Win32::{
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        UI::HiDpi::GetDpiForWindow,
    };
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    assert!(unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool());
    let scale = |value| value * unsafe { GetDpiForWindow(owner) }.max(96) as i32 / 96;
    let mut area = info.rcWork;
    area.left += scale(24);
    area.top += scale(24);
    area.right = area.right.min(area.left + scale(if narrow { 270 } else { 330 }));
    area.bottom = area.bottom.min(area.top + scale(350));
    area
}

fn change_review_fits(dialog: HWND, area: RECT, scenario: Scenario) -> Option<()> {
    use windows::Win32::UI::{
        Controls::EM_GETFIRSTVISIBLELINE,
        WindowsAndMessaging::{ES_READONLY, GWL_STYLE, GetWindowRect, IDCANCEL, IsWindowVisible, SB_BOTTOM, SB_TOP, WM_VSCROLL, WS_VSCROLL},
    };
    let contains = |outer: RECT, inner: RECT| {
        inner.left < inner.right && inner.top < inner.bottom && outer.left <= inner.left
            && inner.right <= outer.right && outer.top <= inner.top && inner.bottom <= outer.bottom
    };
    let bounds = |window| {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(window, &mut rect) }.ok().map(|()| rect)
    };
    let frame = bounds(dialog)?;
    let control = |id| unsafe { GetDlgItem(Some(dialog), id) }.ok();
    let cancel = control(IDCANCEL.0)?;
    let after = control(109)?;
    if !contains(area, frame) || (matches!(scenario, Scenario::Escape) && unsafe { GetFocus() } != cancel) {
        return None;
    }
    let mut rectangles = Vec::new();
    for id in [i32::from(DOCUMENT_CHANGE_BEFORE_LABEL), 108, i32::from(DOCUMENT_CHANGE_AFTER_LABEL), 109, IDOK.0, IDCANCEL.0] {
        let child = control(id)?;
        let bounds = bounds(child)?;
        if !unsafe { IsWindowVisible(child) }.as_bool() || !contains(frame, bounds) {
            eprintln!("Change approval child {id} at {bounds:?} is outside frame {frame:?}");
            return None;
        }
        if matches!(id, 108 | 109) {
            let style = unsafe { GetWindowLongPtrW(child, GWL_STYLE) } as u32;
            let required = ES_READONLY as u32 | WS_VSCROLL.0;
            if style & required != required { return None; }
        }
        rectangles.push(bounds);
    }
    if !rectangles[..5].windows(2).all(|pair| pair[0].bottom <= pair[1].top)
        || (rectangles[4].bottom > rectangles[5].top && rectangles[4].right > rectangles[5].left)
    {
        return None;
    }
    if matches!(scenario, Scenario::Long) {
        unsafe { SendMessageW(after, WM_VSCROLL, Some(WPARAM(SB_BOTTOM.0 as usize)), None) };
        let line = unsafe { SendMessageW(after, EM_GETFIRSTVISIBLELINE, None, None) }.0;
        unsafe { SendMessageW(after, WM_VSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None) };
        if line <= 0 { return None; }
    }
    eprintln!("Change approval fits {frame:?} inside work area {area:?}");
    Some(())
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((scenario, ticks)) = DRIVER.get() else { return };
    let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| {
        popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner)
    });
    if ticks >= 120 {
        DRIVER.set(None);
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(dialog) = dialog {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
        return;
    }
    DRIVER.set(Some((scenario, ticks + 1)));
    let Some(dialog) = dialog else { return };
    DRIVER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        if let Some(area) = TEST_DOCUMENT_CHANGE_WORK_AREA.get() {
            FITTED.set(change_review_fits(dialog, area, scenario).is_some());
        }
        let mixed = matches!(scenario, Scenario::Escape);
        let first = if matches!(scenario, Scenario::Long) { "가".repeat(10_000) + "끝" } else { "한글".into() };
        let second = if mixed { "CD" } else { "변경" };
        let summary = if mixed { "검토 대상 2개 · 변경 1개 · 미변경 1개" } else { "검토 대상 2개 · 변경 2개 · 미변경 0개" };
        let operation = if mixed { "미변경" } else { "교체" };
        let count = first.chars().count();
        COMPARED.set([(108, "AB", "CD"), (109, first.as_str(), second)].into_iter().all(|(id, first, second)| {
            let Ok(control) = GetDlgItem(Some(dialog), id) else { return false };
            let mut buffer = vec![0; GetWindowTextLengthW(control).max(0) as usize + 1];
            let length = GetWindowTextW(control, &mut buffer).max(0) as usize;
            let text = String::from_utf16_lossy(&buffer[..length]);
            text.starts_with(summary)
                && text.contains(&format!("본문 · 구역 1 · 문단 1 · 원본 UTF-8 0–2 · 교체 (2 → {count}자)\r\n{first}"))
                && text.ends_with(&format!("본문 · 구역 1 · 문단 1 · 원본 UTF-8 2–4 · {operation} (2 → 2자)\r\n{second}"))
        }));
        match scenario {
            Scenario::Escape => {
                let message = MSG { hwnd: GetFocus(), message: WM_KEYDOWN, wParam: WPARAM(VK_ESCAPE.0.into()), ..Default::default() };
                SENT.set(IsDialogMessageW(dialog, &message).as_bool());
                if !SENT.get() { SendMessageW(dialog, WM_CLOSE, None, None); }
            }
            Scenario::Close | Scenario::Long => {
                SendMessageW(dialog, WM_CLOSE, None, None);
                SENT.set(true);
            }
            Scenario::Apply => {
                let Ok(button) = GetDlgItem(Some(dialog), IDOK.0) else {
                    SendMessageW(dialog, WM_CLOSE, None, None);
                    return;
                };
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), Some(LPARAM(button.0 as isize)));
                SENT.set(true);
            }
            _ => {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
                SENT.set(true);
            }
        }
    }
}
