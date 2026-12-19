//! 문서 비교 and 버전 비교: the two documents side by side in a read-only window. They scroll
//! together, every difference is marked in both, 이전/다음 항목 goes through them, and 메모로 보기 or
//! 교정 부호로 보기 chooses how they are shown.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

use jueony_editor_native::tracked_changes::{DifferenceKind, DocumentDifference, LineBox};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontIndirectW,
    CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, HALFTONE, HDC,
    HGDIOBJ, IntersectClipRect, InvalidateRect, LOGFONTW, LineTo, MoveToEx, PAINTSTRUCT, PS_SOLID, PatBlt, ROP_CODE, RestoreDC,
    SRCCOPY, SaveDC, ScreenToClient, SelectObject, SetBkMode, SetBrushOrgEx, SetStretchBltMode, SetTextColor, StretchDIBits,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, SetFocus, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetClientRect, GetMessageW, GetWindowLongPtrW, IDC_ARROW, KillTimer, LoadCursorW, MSG, PostQuitMessage, RegisterClassW,
    SW_SHOWMAXIMIZED, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_CLOSE,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEWHEEL, WM_PAINT, WM_QUIT, WM_SIZE, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};

use crate::print_raster::{PrintRasterPage, render_page_sequence};

const CLASS: PCWSTR = w!("JueonyDocumentCompare");
const POLL: usize = 1;
const BAR: i32 = 34;
const HEAD: i32 = 24;
const GAP: f32 = 16.0;
/// The column 메모로 보기 keeps beside each page, in DIPs.
const NOTES: f32 = 190.0;
/// `PatBlt` with the brush ANDed in: a highlighter that leaves the text readable.
const HIGHLIGHT: ROP_CODE = ROP_CODE(0x00A0_00C9);

/// The buttons of the bar, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Previous,
    Next,
    Memos,
    Marks,
    Together,
    Smaller,
    Larger,
    Close,
}

const BUTTONS: [(Button, &str, i32); 8] = [
    (Button::Previous, "◀ 이전 항목", 92),
    (Button::Next, "다음 항목 ▶", 92),
    (Button::Memos, "메모로 보기", 92),
    (Button::Marks, "교정 부호로 보기", 116),
    (Button::Together, "나란히 이동", 92),
    (Button::Smaller, "－", 32),
    (Button::Larger, "＋", 32),
    (Button::Close, "닫기", 64),
];

struct Side {
    name: String,
    /// Width and height of each page in DIPs.
    pages: Vec<(f32, f32)>,
    /// How far the pane is scrolled, in DIPs at 100 %.
    scroll: Cell<f32>,
    requests: Sender<u32>,
    drawn: Receiver<PrintRasterPage>,
    asked: RefCell<HashSet<u32>>,
    rasters: RefCell<HashMap<u32, PrintRasterPage>>,
}

impl Side {
    fn new(name: String, pdf: Vec<u8>, pages: Vec<(f32, f32)>) -> Self {
        let (requests, wanted) = channel::<u32>();
        let (finished, drawn) = channel::<PrintRasterPage>();
        std::thread::spawn(move || {
            while let Ok(page) = wanted.recv() {
                let _ = render_page_sequence(&pdf, std::iter::once(page), 130, |raster| {
                    if finished.send(raster).is_err() { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) }
                });
            }
        });
        Self {
            name, pages, scroll: Cell::new(0.0), requests, drawn,
            asked: RefCell::default(), rasters: RefCell::default(),
        }
    }

    /// Where page `index` starts, in DIPs from the top of the first.
    fn page_top(&self, index: u32) -> f32 {
        self.pages.iter().take(index as usize).map(|(_, height)| height + GAP).sum::<f32>() + GAP
    }

    fn height(&self) -> f32 {
        self.page_top(self.pages.len() as u32)
    }

    /// Takes the finished pages in; true when there was one.
    fn receive(&self) -> bool {
        let mut any = false;
        while let Ok(raster) = self.drawn.try_recv() {
            self.asked.borrow_mut().remove(&raster.index);
            self.rasters.borrow_mut().insert(raster.index, raster);
            any = true;
        }
        any
    }

    /// Keeps the pages near `first..=last` drawn and lets the far ones go.
    fn want(&self, first: u32, last: u32) {
        self.rasters.borrow_mut().retain(|index, _| *index + 3 >= first && *index <= last + 3);
        for index in first..=(last + 1).min((self.pages.len() as u32).saturating_sub(1)) {
            if !self.rasters.borrow().contains_key(&index) && self.asked.borrow_mut().insert(index) {
                let _ = self.requests.send(index);
            }
        }
    }
}

struct View {
    sides: [Side; 2],
    differences: Vec<DocumentDifference>,
    current: Cell<Option<usize>>,
    memos: Cell<bool>,
    together: Cell<bool>,
    zoom: Cell<f32>,
    done: Cell<bool>,
}

fn kind_name(kind: DifferenceKind) -> &'static str {
    match kind {
        DifferenceKind::Inserted => "넣음",
        DifferenceKind::Deleted => "지움",
        DifferenceKind::Changed => "바꿈",
        DifferenceKind::CharacterShape => "글자 모양",
        DifferenceKind::ParagraphShape => "문단 모양",
        DifferenceKind::Object => "개체",
    }
}

fn colour(red: u8, green: u8, blue: u8) -> COLORREF {
    COLORREF(u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16)
}

fn tint(kind: DifferenceKind) -> COLORREF {
    match kind {
        DifferenceKind::Inserted => colour(200, 235, 200),
        DifferenceKind::Deleted => colour(255, 205, 205),
        DifferenceKind::Changed => colour(255, 240, 170),
        DifferenceKind::CharacterShape | DifferenceKind::ParagraphShape => colour(205, 220, 255),
        DifferenceKind::Object => colour(230, 210, 250),
    }
}

/// What the note of a difference says on side `side`.
fn note(difference: &DocumentDifference, side: usize) -> String {
    let head = format!("[{} · {}]", difference.part, kind_name(difference.kind));
    let body = match difference.kind {
        _ if !difference.note.is_empty() => difference.note.clone(),
        DifferenceKind::Inserted if side == 0 => format!("수정한 문서에 넣음: {}", difference.new_text),
        DifferenceKind::Deleted if side == 1 => format!("원본 문서에서 지움: {}", difference.old_text),
        DifferenceKind::Changed if side == 0 => format!("→ {}", difference.new_text),
        DifferenceKind::Changed => format!("← {}", difference.old_text),
        _ => if side == 0 { difference.old_text.clone() } else { difference.new_text.clone() },
    };
    format!("{head} {}", body.replace('\n', "↵ "))
}

impl View {
    fn boxes(&self, index: usize, side: usize) -> &[LineBox] {
        let difference = &self.differences[index];
        if side == 0 { &difference.old_boxes } else { &difference.new_boxes }
    }

    fn scroll_to(&self, side: usize, at: f32) {
        self.sides[side].scroll.set(at.clamp(0.0, (self.sides[side].height() - 200.0).max(0.0)));
    }

    fn scroll_by(&self, side: usize, delta: f32) {
        for index in 0..2 {
            if self.together.get() || index == side {
                self.scroll_to(index, self.sides[index].scroll.get() + delta);
            }
        }
    }

    /// 이전/다음 항목: both documents go to it.
    fn step(&self, forward: bool) {
        let count = self.differences.len();
        if count == 0 {
            return;
        }
        let index = match (self.current.get(), forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(index), true) => (index + 1) % count,
            (Some(index), false) => (index + count - 1) % count,
        };
        self.current.set(Some(index));
        for side in 0..2 {
            if let Some((page, [_, top, ..])) = self.boxes(index, side).first() {
                self.scroll_to(side, self.sides[side].page_top(*page) + top - 160.0);
            }
        }
    }

    fn press(&self, window: HWND, button: Button) {
        match button {
            Button::Previous => self.step(false),
            Button::Next => self.step(true),
            Button::Memos => self.memos.set(true),
            Button::Marks => self.memos.set(false),
            Button::Together => self.together.set(!self.together.get()),
            Button::Smaller => self.zoom.set((self.zoom.get() - 0.1).max(0.3)),
            Button::Larger => self.zoom.set((self.zoom.get() + 0.1).min(3.0)),
            Button::Close => self.done.set(true),
        }
        redraw(window);
    }

    fn pressed(&self, button: Button) -> bool {
        match button {
            Button::Memos => self.memos.get(),
            Button::Marks => !self.memos.get(),
            Button::Together => self.together.get(),
            _ => false,
        }
    }
}

fn redraw(window: HWND) {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

fn scale(window: HWND) -> f32 {
    match unsafe { GetDpiForWindow(window) } {
        0 => 1.0,
        dpi => dpi as f32 / 96.0,
    }
}

/// The bar's buttons in window pixels.
fn button_places(scale: f32) -> Vec<(Button, &'static str, RECT)> {
    let mut left = 8.0 * scale;
    BUTTONS.iter().map(|(button, label, width)| {
        let place = RECT {
            left: left as i32, top: (5.0 * scale) as i32, right: (left + *width as f32 * scale) as i32,
            bottom: ((BAR - 5) as f32 * scale) as i32,
        };
        left += (*width as f32 + 6.0) * scale;
        (*button, *label, place)
    }).collect()
}

struct Canvas {
    dc: HDC,
    scale: f32,
}

impl Canvas {
    fn fill(&self, place: &RECT, value: COLORREF) {
        unsafe {
            let brush = CreateSolidBrush(value);
            FillRect(self.dc, place, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }

    fn tint(&self, place: &RECT, value: COLORREF) {
        unsafe {
            let brush = CreateSolidBrush(value);
            let old = SelectObject(self.dc, HGDIOBJ(brush.0));
            let _ = PatBlt(self.dc, place.left, place.top, place.right - place.left, place.bottom - place.top, HIGHLIGHT);
            SelectObject(self.dc, old);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }

    fn lines(&self, points: &[(i32, i32)], value: COLORREF, width: i32) {
        let Some((first, rest)) = points.split_first() else { return };
        unsafe {
            let pen = CreatePen(PS_SOLID, width, value);
            let old = SelectObject(self.dc, HGDIOBJ(pen.0));
            let _ = MoveToEx(self.dc, first.0, first.1, None);
            for (x, y) in rest {
                let _ = LineTo(self.dc, *x, *y);
            }
            SelectObject(self.dc, old);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }

    fn frame(&self, place: &RECT, value: COLORREF) {
        let (right, bottom) = (place.right - 1, place.bottom - 1);
        self.lines(&[(place.left, place.top), (right, place.top), (right, bottom), (place.left, bottom), (place.left, place.top)], value, 1);
    }

    fn text(&self, place: RECT, value: &str, points: f32, paint: COLORREF, format: DRAW_TEXT_FORMAT) {
        let mut place = place;
        let mut face = LOGFONTW { lfHeight: -((points * 96.0 / 72.0 * self.scale).round() as i32), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let mut wide: Vec<u16> = value.encode_utf16().collect();
        if wide.is_empty() {
            return;
        }
        unsafe {
            let font = CreateFontIndirectW(&face);
            let old = SelectObject(self.dc, HGDIOBJ(font.0));
            SetBkMode(self.dc, TRANSPARENT);
            SetTextColor(self.dc, paint);
            DrawTextW(self.dc, &mut wide, &mut place, format | DT_NOPREFIX);
            SelectObject(self.dc, old);
            let _ = DeleteObject(HGDIOBJ(font.0));
        }
    }

    fn picture(&self, place: &RECT, raster: &PrintRasterPage) {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: raster.width as i32, biHeight: -(raster.height as i32),
                biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            SetStretchBltMode(self.dc, HALFTONE);
            let _ = SetBrushOrgEx(self.dc, 0, 0, None);
            StretchDIBits(
                self.dc, place.left, place.top, place.right - place.left, place.bottom - place.top, 0, 0,
                raster.width as i32, raster.height as i32, Some(raster.bgrx.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY,
            );
        }
    }
}

fn paint_side(canvas: &Canvas, view: &View, index: usize, pane: RECT) {
    let side = &view.sides[index];
    let zoom = view.zoom.get() * canvas.scale;
    let notes = if view.memos.get() { NOTES * canvas.scale } else { 0.0 };
    let saved = unsafe { SaveDC(canvas.dc) };
    unsafe { IntersectClipRect(canvas.dc, pane.left, pane.top, pane.right, pane.bottom) };
    canvas.fill(&pane, colour(226, 228, 232));

    let room = (pane.right - pane.left) as f32 - notes;
    let visible = (pane.bottom - pane.top) as f32 / zoom;
    let mut shown: Option<(u32, u32)> = None;
    let mut next_note = pane.top as f32;
    for (number, (width, height)) in side.pages.iter().enumerate() {
        let number = number as u32;
        let top = side.page_top(number) - side.scroll.get();
        if top > visible || top + height < 0.0 {
            continue;
        }
        shown = Some(shown.map_or((number, number), |(first, _)| (first, number)));
        let left = pane.left as f32 + ((room - width * zoom) / 2.0).max(6.0);
        let page_top = pane.top as f32 + top * zoom;
        let page = RECT {
            left: left as i32, top: page_top as i32, right: (left + width * zoom) as i32, bottom: (page_top + height * zoom) as i32,
        };
        match side.rasters.borrow().get(&number) {
            Some(raster) => canvas.picture(&page, raster),
            None => canvas.fill(&page, colour(255, 255, 255)),
        }
        for (at, difference) in view.differences.iter().enumerate() {
            let current = view.current.get() == Some(at);
            let mut first = true;
            for (_, [x, y, right, line]) in view.boxes(at, index).iter().filter(|(page, _)| *page == number) {
                let place = RECT {
                    left: (left + x * zoom) as i32, top: (page_top + y * zoom) as i32,
                    right: (left + right * zoom).max(left + x * zoom + 3.0 * canvas.scale) as i32,
                    bottom: (page_top + (y + line) * zoom) as i32,
                };
                draw_mark(canvas, view.memos.get(), difference, index, &place, first);
                if current {
                    canvas.frame(&RECT { left: place.left - 2, top: place.top - 2, right: place.right + 2, bottom: place.bottom + 2 }, colour(230, 90, 0));
                }
                if first && view.memos.get() {
                    let note_left = pane.right as f32 - notes + 4.0 * canvas.scale;
                    let note_top = (place.top as f32).max(next_note);
                    let note_place = RECT {
                        left: note_left as i32, top: note_top as i32, right: pane.right - (6.0 * canvas.scale) as i32,
                        bottom: (note_top + 50.0 * canvas.scale) as i32,
                    };
                    next_note = note_place.bottom as f32 + 4.0 * canvas.scale;
                    let edge = if current { colour(230, 90, 0) } else { colour(150, 150, 150) };
                    canvas.lines(&[(place.right, place.bottom), (page.right.max(place.right), place.bottom), (note_place.left, note_place.top + 8)], edge, 1);
                    canvas.fill(&note_place, colour(255, 253, 235));
                    canvas.frame(&note_place, edge);
                    let inner = RECT { left: note_place.left + 5, top: note_place.top + 2, right: note_place.right - 4, bottom: note_place.bottom - 2 };
                    canvas.text(inner, &note(difference, index), 8.0, colour(40, 40, 40), DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
                }
                first = false;
            }
        }
    }
    if let Some((first, last)) = shown {
        side.want(first, last);
    }
    let _ = unsafe { RestoreDC(canvas.dc, saved) };
}

fn draw_mark(canvas: &Canvas, memos: bool, difference: &DocumentDifference, side: usize, place: &RECT, first: bool) {
    if memos {
        return canvas.tint(place, tint(difference.kind));
    }
    // 교정 부호로 보기: what the original needs to become the changed document.
    let red = colour(210, 30, 30);
    let width = (1.5 * canvas.scale).round().max(1.0) as i32;
    let (left, right, top, bottom) = (place.left, place.right, place.top, place.bottom);
    let middle = (top + bottom) / 2;
    let unit = (4.0 * canvas.scale) as i32;
    let wording = |text: &str| {
        if first && !text.is_empty() {
            let above = RECT { left, top: top - (14.0 * canvas.scale) as i32, right: left + (260.0 * canvas.scale) as i32, bottom: top };
            canvas.text(above, &text.replace('\n', "↵ "), 8.0, red, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
    };
    match (difference.kind, side) {
        (DifferenceKind::Deleted, 0) => {
            canvas.lines(&[(left, middle), (right, middle), (right + unit, middle - unit), (right + 2 * unit, middle)], red, width);
        }
        (DifferenceKind::Inserted, 0) => {
            canvas.lines(&[(left - unit, bottom), (left, bottom - 2 * unit), (left + unit, bottom)], red, width);
            wording(&difference.new_text);
        }
        (DifferenceKind::Changed, 0) => {
            canvas.lines(&[(left, middle), (left + unit, top), (right - unit, top), (right, middle)], red, width);
            wording(&difference.new_text);
        }
        (DifferenceKind::Inserted | DifferenceKind::Changed, _) => canvas.lines(&[(left, bottom), (right, bottom)], red, width),
        (DifferenceKind::Deleted, _) => canvas.lines(&[(left - unit, top), (left, middle), (left + unit, top)], red, width),
        _ => {
            canvas.lines(&[(left, top), (right, top), (right, bottom), (left, bottom), (left, top)], colour(40, 90, 200), 1);
            wording(&difference.note);
        }
    }
}

fn paint(window: HWND, view: &View) {
    let mut record = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(window, &mut record) };
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };
    let (width, height) = (client.right.max(1), client.bottom.max(1));
    unsafe {
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        let old = SelectObject(memory, HGDIOBJ(bitmap.0));
        draw(&Canvas { dc: memory, scale: scale(window) }, view, client);
        let _ = BitBlt(dc, 0, 0, width, height, Some(memory), 0, 0, SRCCOPY);
        SelectObject(memory, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(memory);
        let _ = EndPaint(window, &record);
    }
}

fn panes(client: RECT, scale: f32) -> [RECT; 2] {
    let top = ((BAR + HEAD) as f32 * scale) as i32;
    let middle = client.right / 2;
    [
        RECT { left: 0, top, right: middle - 2, bottom: client.bottom },
        RECT { left: middle + 2, top, right: client.right, bottom: client.bottom },
    ]
}

fn draw(canvas: &Canvas, view: &View, client: RECT) {
    let scale = canvas.scale;
    let bar = (BAR as f32 * scale) as i32;
    canvas.fill(&client, colour(245, 246, 248));
    for (button, label, place) in button_places(scale) {
        canvas.fill(&place, if view.pressed(button) { colour(205, 222, 250) } else { colour(255, 255, 255) });
        canvas.frame(&place, colour(185, 190, 198));
        canvas.text(place, label, 9.0, colour(40, 40, 40), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
    let after = button_places(scale).last().map_or(0, |(_, _, place)| place.right) + (12.0 * scale) as i32;
    let status = match (view.differences.len(), view.current.get()) {
        (0, _) => "두 문서의 내용이 같습니다.".to_owned(),
        (count, None) => format!("다른 곳 {count}개"),
        (count, Some(index)) => format!("다른 곳 {count}개 중 {}번째 · {}", index + 1, note(&view.differences[index], 1)),
    };
    let place = RECT { left: after, top: 0, right: client.right - 8, bottom: bar };
    canvas.text(place, &status, 9.0, colour(60, 60, 60), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    for (index, pane) in panes(client, scale).into_iter().enumerate() {
        let head = RECT { left: pane.left, top: bar, right: pane.right, bottom: pane.top };
        canvas.fill(&head, colour(232, 237, 245));
        let name = format!("{}: {}", if index == 0 { "원본 문서" } else { "수정한 문서" }, view.sides[index].name);
        canvas.text(RECT { left: head.left + 8, ..head }, &name, 9.0, colour(30, 50, 90), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        paint_side(canvas, view, index, pane);
    }
}

/// Zoom at which a page fits its pane.
fn fit(view: &View, window: HWND) {
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };
    let scale = scale(window);
    let room = client.right as f32 / scale / 2.0 - 30.0 - if view.memos.get() { NOTES } else { 0.0 };
    let widest = view.sides.iter().flat_map(|side| side.pages.iter()).map(|(width, _)| *width).fold(1.0_f32, f32::max);
    view.zoom.set((room / widest).clamp(0.3, 1.5));
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> LRESULT {
    let view = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const View).as_ref() };
    let Some(view) = view else { return unsafe { DefWindowProcW(window, message, word, parameter) } };
    let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };
    match message {
        WM_PAINT => paint(window, view),
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => redraw(window),
        WM_TIMER => {
            let received = view.sides.iter().map(Side::receive).fold(false, |any, one| any | one);
            if received {
                redraw(window);
            }
        }
        WM_LBUTTONDOWN => {
            let hit = button_places(scale(window)).into_iter()
                .find(|(_, _, place)| x >= place.left && x < place.right && y >= place.top && y < place.bottom);
            if let Some((button, _, _)) = hit {
                view.press(window, button);
            }
        }
        WM_MOUSEWHEEL => {
            let mut point = POINT { x, y };
            let _ = unsafe { ScreenToClient(window, &mut point) };
            let notches = f32::from((word.0 >> 16) as u16 as i16) / 120.0;
            if unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0 {
                view.press(window, if notches > 0.0 { Button::Larger } else { Button::Smaller });
            } else {
                view.scroll_by(usize::from(point.x >= client.right / 2), -notches * 90.0 / view.zoom.get());
                redraw(window);
            }
        }
        WM_KEYDOWN => {
            let page = (client.bottom as f32 / scale(window) - (BAR + HEAD) as f32).max(100.0) / view.zoom.get() * 0.9;
            let key = word.0 as u16;
            match key {
                _ if key == VK_ESCAPE.0 => view.done.set(true),
                _ if key == VK_DOWN.0 => view.scroll_by(0, 40.0),
                _ if key == VK_UP.0 => view.scroll_by(0, -40.0),
                _ if key == VK_NEXT.0 => view.scroll_by(0, page),
                _ if key == VK_PRIOR.0 => view.scroll_by(0, -page),
                _ if key == VK_HOME.0 => (0..2).for_each(|side| view.scroll_to(side, 0.0)),
                _ if key == VK_END.0 => (0..2).for_each(|side| view.scroll_to(side, f32::MAX)),
                _ if key == VK_RIGHT.0 || key == VK_RETURN.0 => view.step(true),
                _ if key == VK_LEFT.0 => view.step(false),
                _ => return unsafe { DefWindowProcW(window, message, word, parameter) },
            }
            redraw(window);
        }
        WM_CLOSE => view.done.set(true),
        _ => return unsafe { DefWindowProcW(window, message, word, parameter) },
    }
    LRESULT(0)
}

fn register() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

/// What the window shows of both documents, made away from the window's thread.
struct Compared {
    /// Each one's name, its PDF and its pages' sizes.
    sides: [(String, Vec<u8>, Vec<(f32, f32)>); 2],
    differences: Vec<DocumentDifference>,
}

/// Reads both documents and compares them.
fn prepare(old: (String, Vec<u8>), new: (String, Vec<u8>), progress: &crate::long_work::Progress) -> Result<Compared, &'static str> {
    const UNREADABLE: &str = "비교할 문서를 읽을 수 없습니다.";
    let mut editor = jueony_editor_native::open();
    let first = editor.open_document(&old.1).map_err(|_| "원본 문서를 열 수 없습니다.")?;
    progress.step(1, 5);
    let second = editor.open_document(&new.1).map_err(|_| "수정한 문서를 열 수 없습니다.")?;
    progress.step(2, 5);
    progress.tell("다른 곳을 찾는 중입니다.");
    let differences = editor.document_differences(first, second).map_err(|_| UNREADABLE)?;
    progress.step(3, 5);
    progress.tell("나란히 보일 쪽을 만드는 중입니다.");
    let side = |name: String, version| -> Result<_, &'static str> {
        if progress.stopped() {
            return Err(UNREADABLE);
        }
        let total = editor.page_layout(version, 0..1).map_err(|_| UNREADABLE)?.total_pages;
        let layout = editor.page_layout(version, 0..total).map_err(|_| UNREADABLE)?;
        let pages = layout.pages.iter().map(|page| (page.size.width as f32, page.size.height as f32)).collect();
        let pdf = editor.pdf_bytes(version, 0..total).map_err(|_| UNREADABLE)?;
        Ok((name, pdf, pages))
    };
    let left = side(old.0, first)?;
    progress.step(4, 5);
    Ok(Compared { sides: [left, side(new.0, second)?], differences })
}

impl Compared {
    fn view(self) -> View {
        View {
            sides: self.sides.map(|(name, pdf, pages)| Side::new(name, pdf, pages)), differences: self.differences,
            current: Cell::new(None), memos: Cell::new(true), together: Cell::new(true), zoom: Cell::new(1.0), done: Cell::new(false),
        }
    }
}

/// Shows the two documents side by side until the window closes; `Err` says why it could not.
pub(crate) fn compare(owner: HWND, old: (String, &[u8]), new: (String, &[u8])) -> Result<(), &'static str> {
    const NO_WINDOW: &str = "문서 비교 창을 열 수 없습니다.";
    if !register() {
        return Err(NO_WINDOW);
    }
    let title: Vec<u16> = format!("문서 비교 — {} ↔ {} [읽기 전용]", old.0, new.0).encode_utf16().chain([0]).collect();
    let (old, new) = ((old.0, old.1.to_vec()), (new.0, new.1.to_vec()));
    let view = crate::long_work::run(owner, "문서 비교", "두 문서를 읽는 중입니다.", move |progress| prepare(old, new, progress))
        .map_err(crate::long_work::NoResult::notice)??.view();
    let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| HINSTANCE(module.0));
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0), CLASS, PCWSTR(title.as_ptr()), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 1200, 800,
            Some(owner), None, instance, None,
        )
    }.map_err(|_| NO_WINDOW)?;
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, (&raw const view) as isize);
        SetTimer(Some(window), POLL, 60, None);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(window, SW_SHOWMAXIMIZED);
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(window));
    }
    fit(&view, window);
    view.step(true);
    redraw(window);
    let mut quit = None;
    let mut message = MSG::default();
    while !view.done.get() {
        let got = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if got.0 <= 0 {
            if message.message == WM_QUIT {
                quit = Some(message.wParam.0 as i32);
            }
            break;
        }
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    unsafe {
        let _ = KillTimer(Some(window), POLL);
        let _ = EnableWindow(owner, true);
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let _ = DestroyWindow(window);
        let _ = SetForegroundWindow(owner);
        if let Some(code) = quit {
            PostQuitMessage(code);
        }
    }
    Ok(())
}
