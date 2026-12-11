use std::{env, fs, path::Path, process::Command, thread, time::{Duration, Instant}};

use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open};
use sha2::{Digest, Sha256};
use windows::Win32::{
    Foundation::HANDLE,
    UI::WindowsAndMessaging::{DispatchMessageW, IsWindow, PM_REMOVE, PeekMessageW, SendMessageW, WM_CHAR, WM_COMMAND, WM_PAINT},
};
use windows::core::BOOL;

use crate::{document_menu::MenuCommand, find_dialog::FindDirection, selection::Direction};

use super::{
    LPARAM, LaunchArguments, MSG, WPARAM, Window, configure_dpi, page_view,
    parse_launch_arguments, repaint, report, show_and_draw, surface, wheel_and_repaint,
};

const FIXTURE_PREFIX: &str = "jueony-large-document-performance-";
const FIXTURE_DIRECTORY: &str = "JUEONY_LARGE_WINDOW_PERF_FIXTURE";
const FIXTURE_FORMAT: &str = "JUEONY_LARGE_WINDOW_PERF_FORMAT";
const SCOPED_REGRESSION: &str = "JUEONY_LARGE_WINDOW_PERF_SCOPED_REGRESSION";
const FIXTURE_MARKER: &[u8] = b"Jueony synthetic Korean A4 large benchmark";
const CHILD_CASE: &str = "window::window_performance_test::large_document::native_large_document_trial_process";
const TITLE: &str = "Windows 대형 문서 반응 측정 첫 쪽";
const TAIL: &str = "후반쪽조판측정기준";
const TEXT: &str = "이 합성 문서는 화면에 표시되는 한글과 줄 바꿈, 문단 사이 간격을 반복해서 측정합니다. ";
const TARGET_PAGES: u32 = 72;
const WARMUP: usize = 1;
const TRIALS: usize = 5;
const SETTLE: Duration = Duration::from_millis(1500);

#[test]
#[ignore = "interactive Windows large-document workload in sequential isolated test processes"]
fn native_large_document_baseline() {
    let scratch = tempfile::Builder::new().prefix(FIXTURE_PREFIX).tempdir().unwrap();
    fs::write(scratch.path().join("fixture-marker.txt"), FIXTURE_MARKER).unwrap();
    let regression = env::var_os(SCOPED_REGRESSION).is_some();
    let pages = create_large_fixtures(scratch.path(), regression);
    if regression { assert_eq!(pages, 73); }
    println!(
        "large_fixture=A4_Korean pages={pages} optimized={} arch={} logical_cpus={} cpu_identifier={:?}",
        !cfg!(debug_assertions), env::consts::ARCH,
        thread::available_parallelism().map_or(0, |count| count.get()),
        env::var_os("PROCESSOR_IDENTIFIER").unwrap_or_default(),
    );
    let exe = env::current_exe().unwrap();
    if regression {
        println!("run_id={} executable_sha256={:x} file_cache=parent_generated_and_reopened",
            scratch.path().file_name().unwrap().to_string_lossy(), Sha256::digest(fs::read(&exe).unwrap()));
    }
    for label in ["hwp", "hwpx"] {
        let path = scratch.path().join(format!("합성 대형 문서.{label}"));
        let before = fs::read(&path).unwrap();
        println!("fixture={label} bytes={} sha256={:x}", before.len(), Sha256::digest(&before));
        let mut child = Command::new(&exe)
            .args(["--exact", CHILD_CASE, "--ignored", "--nocapture", "--test-threads=1"])
            .env(FIXTURE_DIRECTORY, scratch.path()).env(FIXTURE_FORMAT, label).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(180);
        let status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("synthetic {label} performance process exceeded 180 seconds");
            }
            thread::sleep(Duration::from_millis(40));
        };
        assert!(status.success(), "synthetic {label} performance process exited with {status}");
        assert_eq!(fs::read(path).unwrap(), before, "synthetic source changed");
        println!("source_unchanged={label}");
    }
}

fn create_large_fixtures(directory: &Path, varied: bool) -> u32 {
    let mut editor = open();
    let mut version = editor.create_document().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    version = editor.replace_text(ReplaceText {
        version, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: TITLE,
    }).unwrap();
    let mut end = TextPosition { paragraph: first, byte: TITLE.len() };
    let repeated_text = TEXT.repeat(42);
    for index in 1..=140 {
        let appended = editor.split_paragraph(version, end).unwrap();
        let text = if varied { format!("{index:04} {}", varied_text(index)) } else { format!("{index:04} {repeated_text}") };
        version = editor.replace_text(ReplaceText {
            version: appended.version,
            range: TextRange { paragraph: appended.caret.paragraph, bytes: 0..0 },
            replacement: &text,
        }).unwrap();
        end = TextPosition { paragraph: appended.caret.paragraph, byte: text.len() };
        if (varied || index % 4 == 0)
            && editor.page_layout(version, 0..0).unwrap().total_pages >= if varied { 73 } else { TARGET_PAGES }
        {
            break;
        }
    }
    let appended = editor.split_paragraph(version, end).unwrap();
    version = editor.replace_text(ReplaceText {
        version: appended.version,
        range: TextRange { paragraph: appended.caret.paragraph, bytes: 0..0 },
        replacement: TAIL,
    }).unwrap();
    let pages = editor.page_layout(version, 0..0).unwrap().total_pages;
    assert!((60..=200).contains(&pages), "synthetic A4 page count {pages}");
    for (label, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let path = directory.join(format!("합성 대형 문서.{label}"));
        let bytes = editor.encode_document(version, format).unwrap();
        fs::write(&path, bytes).unwrap();
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.page_layout(reopened, 0..0).unwrap().total_pages, pages);
        assert_eq!(editor.paragraph(reopened, first), Ok(TITLE));
        assert_eq!(editor.paragraph(reopened, appended.caret.paragraph), Ok(TAIL));
        editor.close_document(reopened).unwrap();
    }
    pages
}

// Preserve the low-repeat input used in the scoped current-page comparisons.
fn varied_text(index: usize) -> String {
    let mut state = index as u32 + 0x939a4;
    (0..42 * TEXT.chars().count()).map(|offset| {
        if offset % 7 == 6 { return ' '; }
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        char::from_u32(0xac00 + (state >> 12) % 11172).unwrap()
    }).collect()
}

#[test]
#[ignore = "launched by the owning large-document benchmark"]
fn native_large_document_trial_process() {
    let Some(directory) = env::var_os(FIXTURE_DIRECTORY).map(std::path::PathBuf::from) else { return };
    let label = env::var(FIXTURE_FORMAT).unwrap();
    assert!(matches!(label.as_str(), "hwp" | "hwpx"));
    assert!(directory.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(FIXTURE_PREFIX)));
    assert_eq!(fs::read(directory.join("fixture-marker.txt")).unwrap(), FIXTURE_MARKER);
    let path = directory.join(format!("합성 대형 문서.{label}"));
    configure_dpi().unwrap();
    println!("format={label} measurement_pid={} memory_idle_ms={} warmup={WARMUP} trials={TRIALS}", std::process::id(), SETTLE.as_millis());
    measure_document(&path, true);
    for _ in 0..WARMUP {
        measure_document(&path, false);
    }
    let trials: Vec<_> = (0..TRIALS).map(|_| measure_document(&path, false)).collect();
    println!("format={label} verified_destroyed_windows={}", 1 + WARMUP + TRIALS);
    println!("metric,min_ms,p50_ms,p95_ms,max_ms");
    report("window_create_to_blank_frame", trials.iter().map(|trial| trial.blank));
    report("open_to_first_frame", trials.iter().map(|trial| trial.first));
    report("first_wheel_to_frame", trials.iter().map(|trial| trial.first_scroll));
    report("first_edit_to_frame", trials.iter().map(|trial| trial.first_edit));
    report("search_tail_to_frame", trials.iter().map(|trial| trial.rear));
    report("rear_wheel_to_frame", trials.iter().map(|trial| trial.rear_scroll));
    report("rear_edit_to_frame", trials.iter().map(|trial| trial.rear_edit));
    if env::var_os(SCOPED_REGRESSION).is_some() {
        report("first_f3_to_frame", trials.iter().filter_map(|trial| trial.first_f3));
        report("rear_f3_to_frame", trials.iter().filter_map(|trial| trial.rear_f3));
    }
    report("window_destroy", trials.iter().map(|trial| trial.destroy));
}

struct LargeTrial {
    blank: Duration,
    first: Duration,
    first_scroll: Duration,
    first_edit: Duration,
    first_f3: Option<Duration>,
    rear: Duration,
    rear_scroll: Duration,
    rear_edit: Duration,
    rear_f3: Option<Duration>,
    destroy: Duration,
}

fn measure_document(path: &Path, measure_memory: bool) -> LargeTrial {
    // Each window has its own thread so queued paint and quit messages end with that trial.
    thread::scope(|scope| scope.spawn(|| run_window_trial(path, measure_memory)).join().unwrap())
}

fn run_window_trial(path: &Path, measure_memory: bool) -> LargeTrial {
    let started = Instant::now();
    let window = Window::create().unwrap();
    show_and_draw(&window);
    let blank = started.elapsed();
    if measure_memory {
        println!("surface={:?}", surface(&window));
        sample_idle(&window, "blank");
    }

    let started = Instant::now();
    let launch = parse_launch_arguments([path.as_os_str().to_owned()]).unwrap();
    let LaunchArguments::Open(path) = launch else { panic!("expected an owned synthetic launch fixture") };
    window.state.open_document_path(window.hwnd, path.clone());
    repaint(&window, "large document first page");
    let first = started.elapsed();
    let total_pages = {
        let preview = window.state.preview.borrow();
        assert_eq!(preview.file_path().and_then(Path::file_name), path.file_name());
        assert_eq!(preview.page().unwrap().index, 0);
        assert_eq!(preview.text_snapshot().unwrap().text, TITLE);
        assert!(!preview.has_unsaved_changes());
        assert!(window.state.recent_profile.borrow().is_none() && window.state.recovery.borrow().is_none());
        preview.page_count().unwrap()
    };
    assert!((60..=200).contains(&total_pages));
    if measure_memory {
        sample_idle(&window, "first_page_loaded");
    }
    let regression = env::var_os(SCOPED_REGRESSION).is_some();
    let first_scroll = scroll_visible_page(&window);
    let first_edit = type_and_check(&window, 0, regression && measure_memory);

    let started = Instant::now();
    let bounds = window.state.preview.borrow_mut().find_body(TAIL, FindDirection::Forward).unwrap();
    let rear_index = window.state.preview.borrow().page().unwrap().index;
    window.state.reveal_search_match(window.hwnd, rear_index, bounds);
    repaint(&window, "large document rear search result");
    let rear = started.elapsed();
    assert!(rear_index >= total_pages * 4 / 5 && rear_index < total_pages);
    assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, TAIL);
    let rear_scroll = scroll_visible_page(&window);
    window.state.preview.borrow_mut().move_horizontal(Direction::Right, false);
    let rear_edit = type_and_check(&window, rear_index, regression && measure_memory);
    if measure_memory {
        println!("validated_first_page=1 validated_rear_page={} total_pages={total_pages}", rear_index + 1);
        sample_idle(&window, "rear_page_after_two_edits");
    }
    let rear_f3 = regression.then(|| select_and_check(&window, rear_index, "후반쪽조판측정기준검", measure_memory));
    let first_f3 = regression.then(|| {
        let bounds = window.state.preview.borrow_mut().find_body(TITLE, FindDirection::Forward).unwrap();
        window.state.reveal_search_match(window.hwnd, 0, bounds);
        window.state.preview.borrow_mut().move_horizontal(Direction::Right, false);
        repaint(&window, "return to first page for F3");
        select_and_check(&window, 0, "쪽", measure_memory)
    });
    let hwnd = window.hwnd;
    assert!(unsafe { IsWindow(Some(hwnd)) }.as_bool());
    let started = Instant::now();
    drop(window);
    let destroy = started.elapsed();
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    LargeTrial { blank, first, first_scroll, first_edit, first_f3, rear, rear_scroll, rear_edit, rear_f3, destroy }
}

fn select_and_check(window: &Window, page: u32, expected_word: &str, record: bool) -> Duration {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, SetFocus, VK_ESCAPE, VK_F3},
        WindowsAndMessaging::WM_KEYDOWN,
    };
    unsafe {
        let _ = SetActiveWindow(window.hwnd);
        let _ = SetFocus(Some(window.hwnd));
        assert_eq!(GetFocus(), window.hwnd);
    }
    // The preceding search and edit leave the caret at the end of the marker.
    // Place it inside the last word so the first F3 selects a nonempty range.
    window.state.preview.borrow_mut().move_horizontal(Direction::Left, false);
    repaint(window, "position caret inside the F3 word");
    let (text, version) = {
        let preview = window.state.preview.borrow();
        let current = preview.text_snapshot().unwrap();
        (current.text.to_owned(), current.version)
    };
    let started = Instant::now();
    // Hangul's F3 starts the block on the first press and takes the word on the second.
    unsafe { SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_F3.0.into())), Some(LPARAM(1))) };
    unsafe { SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_F3.0.into())), Some(LPARAM(1))) };
    repaint(window, "F3 block selection");
    let elapsed = started.elapsed();
    {
        let preview = window.state.preview.borrow();
        let current = preview.text_snapshot().unwrap();
        let anchor = current.anchor.unwrap();
        assert_eq!(preview.page().unwrap().index, page);
        assert_eq!((current.version, current.text), (version, text.as_str()));
        assert_eq!(text.get(anchor..current.caret), Some(expected_word));
        let caret = preview.active_caret_at(current.caret).unwrap();
        let other = preview.active_caret_at(anchor).unwrap();
        assert_eq!((caret.page_index, other.page_index), (page, page));
        assert!(caret.x.is_finite() && caret.y.is_finite() && caret.height > 0.0);
        if record {
            println!("selection_proof page={page} anchor={anchor} caret={} xyh={},{},{}", current.caret, caret.x, caret.y, caret.height);
        }
    }
    let selected = record.then(|| sample_selection_frame(window, page, "selected"));
    unsafe { SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0.into())), Some(LPARAM(1))) };
    repaint(window, "cancel F3 block selection");
    {
        let preview = window.state.preview.borrow();
        let current = preview.text_snapshot().unwrap();
        assert_eq!((current.version, current.text, current.anchor), (version, text.as_str(), None));
    }
    if let Some(selected) = selected {
        assert_ne!(sample_selection_frame(window, page, "cleared"), selected);
    }
    elapsed
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn sample_selection_frame(window: &Window, page: u32, stage: &str) -> String {
    let frame = surface(window);
    let points = (4..frame.height as i32).step_by(4)
        .flat_map(|y| (4..frame.width as i32).step_by(4).map(move |x| (x, y))).collect();
    window.state.renderer.borrow_mut().sample_window_pixels(points);
    repaint(window, stage);
    let renderer = window.state.renderer.borrow();
    let pixels = renderer.sampled_window_pixels();
    assert!(!pixels.is_empty());
    assert!(pixels.iter().any(|pixel| pixel & 0xffffff == 0xffffff));
    // GetPixel returns COLORREF, with the red byte first.
    let highlight = pixels.iter().filter(|&&pixel| pixel & 0xffffff == 0xf8dec9).count();
    assert_eq!(highlight > 0, stage == "selected", "F3 highlight, page {page}");
    let mut hash = Sha256::new();
    for pixel in pixels {
        hash.update((pixel & 0xffffff).to_le_bytes());
    }
    let digest = format!("{:x}", hash.finalize());
    println!("selection_pixels page={page} stage={stage} samples={} highlight={highlight} sha256={digest}", pixels.len());
    digest
}

#[cfg(not(feature = "native-isolated-desktop-tests"))]
fn sample_selection_frame(_: &Window, _: u32, _: &str) -> String {
    panic!("Scoped regression requires native-isolated-desktop-tests for HWND pixel readback");
}

fn scroll_visible_page(window: &Window) -> Duration {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ActualSize as usize)), None) };
    repaint(window, "large document actual size");
    let before = page_view(window);
    let elapsed = wheel_and_repaint(window, -120, 0);
    let after = page_view(window);
    assert!(after.top < before.top);
    assert_eq!(after.zoom, before.zoom);
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::FitPage as usize)), None) };
    repaint(window, "large document fit page");
    elapsed
}

fn type_and_check(window: &Window, expected_page: u32, check_history: bool) -> Duration {
    const INPUT: char = '검';
    let (expected, original) = {
        let preview = window.state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        assert!(snapshot.anchor.is_none());
        let mut expected = snapshot.text.to_owned();
        expected.insert(snapshot.caret, INPUT);
        (expected, check_history.then(|| (snapshot.text.to_owned(), snapshot.caret)))
    };
    let started = Instant::now();
    unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(INPUT as usize)), Some(LPARAM(1))) };
    repaint(window, "large document committed Hangul");
    let elapsed = started.elapsed();
    {
        let preview = window.state.preview.borrow();
        assert_eq!(preview.text_snapshot().unwrap().text, expected);
        assert_eq!(preview.page().unwrap().index, expected_page);
        assert!(preview.has_unsaved_changes());
    }
    if let Some((original, original_caret)) = original {
        let committed_caret = original_caret + INPUT.len_utf8();
        let history_caret = original.floor_char_boundary(committed_caret.min(original.len()));
        report_edit_caret(window, expected_page, "edit", committed_caret);
        for (command, stage, text) in [
            (MenuCommand::Undo, "undo", original.as_str()),
            (MenuCommand::Redo, "redo", expected.as_str()),
        ] {
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
            repaint(window, stage);
            assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, text);
            report_edit_caret(window, expected_page, stage, history_caret);
        }
    }
    elapsed
}

fn report_edit_caret(window: &Window, page: u32, stage: &str, expected_byte: usize) {
    let preview = window.state.preview.borrow();
    let snapshot = preview.text_snapshot().unwrap();
    assert_eq!(snapshot.caret, expected_byte, "{stage} caret");
    let caret = preview.active_caret_at(snapshot.caret).unwrap();
    assert_eq!((preview.page().unwrap().index, caret.page_index, snapshot.anchor), (page, page, None));
    assert!(caret.x.is_finite() && caret.y.is_finite() && caret.height > 0.0);
    println!("ui_caret page={page} stage={stage} byte={} xyh={},{},{}", snapshot.caret, caret.x, caret.y, caret.height);
}

fn sample_idle(window: &Window, stage: &str) {
    let started = Instant::now();
    while started.elapsed() < SETTLE {
        let mut message = MSG::default();
        for _ in 0..32 {
            if !unsafe { PeekMessageW(&mut message, Some(window.hwnd), WM_PAINT, WM_PAINT, PM_REMOVE) }.as_bool() {
                break;
            }
            if message.message == WM_PAINT {
                unsafe { DispatchMessageW(&message) };
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    let (working_set, private_commitment) = process_memory();
    println!("memory stage={stage} settled_ms={} working_set_bytes={working_set} private_commitment_bytes={private_commitment}", started.elapsed().as_millis());
}

#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCountersEx {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
}

fn process_memory() -> (usize, usize) {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentProcess() -> HANDLE);
    windows::core::link!("kernel32.dll" "system" fn K32GetProcessMemoryInfo(
        process: HANDLE, counters: *mut ProcessMemoryCountersEx, bytes: u32
    ) -> BOOL);
    let cb = size_of::<ProcessMemoryCountersEx>() as u32;
    let mut counters = ProcessMemoryCountersEx { cb, ..Default::default() };
    assert!(unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, cb) }.as_bool());
    assert!(counters.working_set_size > 0 && counters.private_usage > 0);
    (counters.working_set_size, counters.private_usage)
}
