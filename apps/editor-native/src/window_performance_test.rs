use std::{collections::BTreeSet, fs, path::{Path, PathBuf}, time::{Duration, Instant}};

use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open};
use sha2::{Digest, Sha256};
use windows::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RDW_INVALIDATE, RedrawWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOP, IsWindowVisible, PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE, SendMessageW, WM_QUIT,
};

use super::{
    IsWindow, LPARAM, LaunchArguments, MK_CONTROL, MSG, ShowWindow, WM_CHAR, WM_MOUSEWHEEL, WM_PAINT,
    WPARAM, Window, SWP_NOACTIVATE, SetWindowPos, client_size, configure_dpi, dpi, parse_launch_arguments,
};
use crate::page::Page;

#[path = "window_large_document_performance_test.rs"]
mod large_document;

const WARMUP: usize = 3;
const TRIALS: usize = 30;
const TITLE: &str = "Windows 편집기 반응 측정 문서";
const CHARACTER_INPUT: &str = "한📝글";
const BODY_LINES: usize = 52;

struct Fixture {
    label: &'static str,
    path: PathBuf,
    bytes: Vec<u8>,
}

struct FileTrial {
    open_to_frame: Duration,
    scroll_to_frame: Duration,
    zoom_to_frame: Duration,
    destroy: Duration,
}

struct Trial {
    create: Duration,
    create_to_frame: Duration,
    character_dispatch: Duration,
    character_to_frame: Duration,
    destroy: Duration,
    files: [FileTrial; 2],
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Surface {
    dpi: u32,
    width: u32,
    height: u32,
}

#[test]
#[ignore = "interactive Windows performance baseline, no elapsed time thresholds"]
fn native_window_response_baseline() {
    configure_dpi().unwrap();
    let scratch = tempfile::Builder::new().prefix("jueony-window-performance-").tempdir().unwrap();
    let (fixtures, pages) = create_fixtures(scratch.path());
    println!(
        "window_profile={} arch={} logical_cpus={} processor_identifier={:?} warmup={WARMUP} trials={TRIALS}",
        if cfg!(debug_assertions) { "debug" } else { "optimized" },
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |count| count.get()),
        std::env::var_os("PROCESSOR_IDENTIFIER").unwrap_or_default(),
    );
    println!("workload=A4 Korean pages={pages} body_lines={BODY_LINES} input_utf16_units={}", CHARACTER_INPUT.encode_utf16().count());
    for input in &fixtures {
        println!("fixture={} bytes={} sha256={:x}", input.label, input.bytes.len(), Sha256::digest(&input.bytes));
    }

    for _ in 0..WARMUP {
        run_trial(&fixtures, &mut BTreeSet::new());
    }
    let mut surfaces = BTreeSet::new();
    let trials: Vec<_> = (0..TRIALS).map(|_| run_trial(&fixtures, &mut surfaces)).collect();
    for surface in surfaces {
        println!("surface_dpi={} client_px={}x{}", surface.dpi, surface.width, surface.height);
    }
    for input in &fixtures {
        assert_eq!(fs::read(&input.path).unwrap(), input.bytes, "source content changed during the benchmark");
    }
    println!("destroyed_and_verified={} warmup_windows={} measured_windows={} fixtures_unchanged=true",
        3 * (WARMUP + TRIALS), 3 * WARMUP, 3 * TRIALS);
    println!("metric,min_ms,p50_ms,p95_ms,max_ms");
    report("window_create", trials.iter().map(|trial| trial.create));
    report("create_to_first_frame", trials.iter().map(|trial| trial.create_to_frame));
    report("wm_char_dispatch", trials.iter().map(|trial| trial.character_dispatch));
    report("wm_char_to_frame", trials.iter().map(|trial| trial.character_to_frame));
    report("blank_window_destroy", trials.iter().map(|trial| trial.destroy));
    for (index, fixture) in fixtures.iter().enumerate() {
        report(&format!("{}_open_to_first_frame", fixture.label), trials.iter().map(|trial| trial.files[index].open_to_frame));
        report(&format!("{}_wheel_scroll_to_frame", fixture.label), trials.iter().map(|trial| trial.files[index].scroll_to_frame));
        report(&format!("{}_ctrl_wheel_zoom_to_frame", fixture.label), trials.iter().map(|trial| trial.files[index].zoom_to_frame));
        report(&format!("{}_window_destroy", fixture.label), trials.iter().map(|trial| trial.files[index].destroy));
    }
}

fn create_fixtures(scratch: &Path) -> ([Fixture; 2], u32) {
    let mut editor = open();
    let mut version = editor.create_document().unwrap();
    let mut paragraph = Paragraph { section: 0, index: 0 };
    for (index, text) in std::iter::once(TITLE.to_owned()).chain((1..=BODY_LINES).map(|number| {
        format!("{number:02} 업무 문서의 한국어 본문과 페이지 이동을 확인합니다.")
    })).enumerate() {
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: &text,
        }).unwrap();
        if index < BODY_LINES {
            let next = editor.split_paragraph(version, TextPosition { paragraph, byte: text.len() }).unwrap();
            version = next.version;
            paragraph = next.caret.paragraph;
        }
    }
    let pages = editor.page_layout(version, 0..0).unwrap().total_pages;
    assert!(pages >= 2);
    let fixtures = [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)].map(|(label, format)| {
        let path = scratch.join(format!("합성 성능 문서.{label}"));
        let bytes = editor.encode_document(version, format).unwrap();
        fs::write(&path, &bytes).unwrap();
        let reopened = editor.open_file(path.clone()).unwrap();
        assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }).unwrap(), TITLE);
        assert_eq!(editor.page_layout(reopened, 0..0).unwrap().total_pages, pages);
        editor.close_document(reopened).unwrap();
        Fixture { label, path, bytes }
    });
    (fixtures, pages)
}

fn run_trial(fixtures: &[Fixture; 2], surfaces: &mut BTreeSet<Surface>) -> Trial {
    let started = Instant::now();
    let window = Window::create().unwrap();
    let create = started.elapsed();
    show_and_draw(&window);
    let create_to_frame = started.elapsed();
    surfaces.insert(surface(&window));

    let started = Instant::now();
    for unit in CHARACTER_INPUT.encode_utf16() {
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
    let character_dispatch = started.elapsed();
    repaint(&window, "committed text");
    let character_to_frame = started.elapsed();
    {
        let preview = window.state.preview.borrow();
        let text: String = preview.page().unwrap().text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(text, CHARACTER_INPUT);
        assert!(preview.has_unsaved_changes());
    }
    let destroy = destroy(window);
    let files = [measure_file(&fixtures[0], surfaces), measure_file(&fixtures[1], surfaces)];
    Trial { create, create_to_frame, character_dispatch, character_to_frame, destroy, files }
}

fn measure_file(fixture: &Fixture, surfaces: &mut BTreeSet<Surface>) -> FileTrial {
    let window = Window::create().unwrap();
    show_and_draw(&window);
    surfaces.insert(surface(&window));
    let started = Instant::now();
    let launch = parse_launch_arguments([fixture.path.clone().into_os_string()]).unwrap();
    let LaunchArguments::Open(path) = launch else { panic!("expected a synthetic launch file") };
    // Follow the launch path's document opening without resolving a user profile or starting its timers.
    window.state.open_document_path(window.hwnd, path);
    repaint(&window, fixture.label);
    let open_to_frame = started.elapsed();
    {
        let preview = window.state.preview.borrow();
        assert_eq!(preview.file_path().and_then(Path::file_name), fixture.path.file_name());
        assert_eq!(preview.text_snapshot().unwrap().text, TITLE);
        assert_eq!(preview.page().unwrap().index, 0);
        assert!(!preview.has_unsaved_changes());
        assert!(window.state.recent_profile.borrow().is_none() && window.state.recovery.borrow().is_none());
    }

    let mut view = window.state.view.get();
    view.actual_size();
    window.state.view.set(view);
    repaint(&window, "actual size setup");
    let before_scroll = page_view(&window);
    let scroll_to_frame = wheel_and_repaint(&window, -120, 0);
    let after_scroll = page_view(&window);
    assert!(after_scroll.top < before_scroll.top);
    assert_eq!(after_scroll.zoom, before_scroll.zoom);
    let zoom_to_frame = wheel_and_repaint(&window, 120, MK_CONTROL);
    assert!(page_view(&window).zoom > after_scroll.zoom);
    let destroy = destroy(window);
    FileTrial { open_to_frame, scroll_to_frame, zoom_to_frame, destroy }
}

fn show_and_draw(window: &Window) {
    unsafe { SetWindowPos(window.hwnd, Some(HWND_TOP), 64, 64, 1050, 820, SWP_NOACTIVATE) }.unwrap();
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    assert!(unsafe { IsWindowVisible(window.hwnd) }.as_bool());
    assert!(window.state.paint_error.get().is_none());
}

fn repaint(window: &Window, stage: &str) {
    window.state.first_frame.set(false);
    let updated = unsafe {
        RedrawWindow(Some(window.hwnd), None, None, RDW_INVALIDATE | RDW_INTERNALPAINT)
    }.as_bool();
    // A non-activating test window's paint may remain queued. Deliver the test
    // frame through its native window procedure with the invalid region in place.
    unsafe { SendMessageW(window.hwnd, WM_PAINT, None, None) };
    assert!(
        updated && window.state.first_frame.get() && window.state.paint_error.get().is_none(),
        "{stage} paint failed for {:?}, visible={}, redraw_returned={updated}, d2d_error={:?}",
        surface(window), unsafe { IsWindowVisible(window.hwnd) }.as_bool(), window.state.paint_error.get(),
    );
}

fn surface(window: &Window) -> Surface {
    let size = client_size(window.hwnd).unwrap();
    Surface { dpi: dpi(window.hwnd), width: size.width, height: size.height }
}

fn page_view(window: &Window) -> Page {
    let surface = surface(window);
    let scale = 96.0 / surface.dpi as f32;
    window.state.view.get().page(
        surface.width as f32 * scale,
        surface.height as f32 * scale,
        window.state.preview.borrow().sheet(),
    )
}

fn wheel_and_repaint(window: &Window, delta: i16, modifiers: usize) -> Duration {
    let word = WPARAM((delta as u16 as usize) << 16 | modifiers);
    let started = Instant::now();
    unsafe { SendMessageW(window.hwnd, WM_MOUSEWHEEL, Some(word), Some(LPARAM(0))) };
    repaint(window, if modifiers == 0 { "wheel scroll" } else { "Control-wheel zoom" });
    started.elapsed()
}

fn destroy(window: Window) -> Duration {
    let hwnd = window.hwnd;
    let started = Instant::now();
    drop(window);
    let elapsed = started.elapsed();
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    let mut message = MSG::default();
    // DestroyWindow posts WM_QUIT to this private test thread. Remove that message before the next trial.
    assert!(unsafe { PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());
    assert_eq!(message.message, WM_QUIT);
    elapsed
}

fn report(metric: &str, timings: impl Iterator<Item = Duration>) {
    let mut timings: Vec<_> = timings.collect();
    timings.sort_unstable();
    let rank = |percent: usize| timings[(timings.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1_000.0;
    println!("{metric},{:.3},{:.3},{:.3},{:.3}", timings[0].as_secs_f64() * 1_000.0, rank(50), rank(95), rank(100));
}
