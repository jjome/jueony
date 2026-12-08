//! Hangul 2024's 문자표 (character table): tabs of character sets, a category list, a glyph grid,
//! recently used characters and an 입력 문자 field that collects what 넣기 inserts.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, FillRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, LOGFONTW, LineTo, MoveToEx,
    PS_SOLID, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH, ScreenToClient,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetCursorPos, GetDlgItem, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, BM_GETCHECK, IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL,
    LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN, WM_MOUSEWHEEL,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const CATEGORY: u16 = 1300;
const GRID: u16 = 1301;
const RECENT: u16 = 1302;
const INPUT: u16 = 1303;
const CODE: u16 = 1304;
const CHOOSE: u16 = 1305;
const ZOOM: u16 = 1306;
const REGISTER: u16 = 1307;
/// The 사용자 문자표 category that holds what 등록 saved.
const REGISTERED: &str = "사용자 등록 문자";
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const COLUMNS: usize = 16;
const CELL: i32 = 30;
const RECENT_LIMIT: usize = 16;

enum Source {
    Text(&'static str),
    Range(u32, u32),
}

type Category = (&'static str, Source);

/// Character sets in KS X 1001 groupings, shared by the 사용자, 한글(HNC) and 완성형(KS) tabs.
const KS: &[Category] = &[
    ("기호1", Source::Text("\u{3000}、。·‥…¨〃­―∥＼∼‘’“”〔〕〈〉《》「」『』【】±×÷≠≤≥∞∴°′″℃Å￠￡￥♂♀∠⊥⌒∂∇≡≒§※☆★○●◎◇◆□■△▲▽▼→←↑↓↔〓≪≫√∽∝∵∫∬∈∋⊆⊇⊂⊃∪∩∧∨￢")),
    ("기호2", Source::Text("⇒⇔∀∃´～ˇ˘˝˚˙¸˛¡¿ː∮∑∏¤℉‰◁◀▷▶♤♠♡♥♧♣⊙◈▣◐◑▒▤▥▨▧▦▩♨☏☎☜☞¶†‡↕↗↙↖↘♭♩♪♬㉿㈜№㏇™㏂㏘℡€®")),
    ("영어/숫자", Source::Text("０１２３４５６７８９ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩⅰⅱⅲⅳⅴⅵⅶⅷⅸⅹＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚ")),
    ("한글자모", Source::Range(0x3131, 0x318E)),
    ("그리스어", Source::Text("ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρστυφχψω")),
    ("선문자", Source::Range(0x2500, 0x254B)),
    ("단위기호", Source::Range(0x3380, 0x33DD)),
    ("원문자", Source::Text("㉠㉡㉢㉣㉤㉥㉦㉧㉨㉩㉪㉫㉬㉭㉮㉯㉰㉱㉲㉳㉴㉵㉶㉷㉸㉹㉺㉻ⓐⓑⓒⓓⓔⓕⓖⓗⓘⓙⓚⓛⓜⓝⓞⓟⓠⓡⓢⓣⓤⓥⓦⓧⓨⓩ①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮")),
    ("괄호문자", Source::Text("㈀㈁㈂㈃㈄㈅㈆㈇㈈㈉㈊㈋㈌㈍㈎㈏㈐㈑㈒㈓㈔㈕㈖㈗㈘㈙㈚㈛⒜⒝⒞⒟⒠⒡⒢⒣⒤⒥⒦⒧⒨⒩⒪⒫⒬⒭⒮⒯⒰⒱⒲⒳⒴⒵⑴⑵⑶⑷⑸⑹⑺⑻⑼⑽⑾⑿⒀⒁⒂")),
    ("히라가나", Source::Range(0x3041, 0x3093)),
    ("가타카나", Source::Range(0x30A1, 0x30F6)),
    ("러시아어", Source::Text("АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя")),
    ("특수외국어", Source::Text("ÆÐªĦĲĿŁØŒºÞŦŊæđðħıĳĸŀłøœßþŧŋŉ")),
    ("분수/첨자", Source::Text("½⅓⅔¼¾⅛⅜⅝⅞¹²³⁴ⁿ₁₂₃₄")),
    ("발음기호(서유럽)", Source::Range(0x0250, 0x02A8)),
    ("서유럽어 추가", Source::Text("ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝàáâãäåçèéêëìíîïñòóôõöùúûüýÿ")),
    ("발음기호(중국)", Source::Range(0x3105, 0x3129)),
];

/// Unicode blocks for the 유니코드 문자표 tab.
const UNICODE: &[Category] = &[
    ("기본 라틴", Source::Range(0x21, 0x7E)),
    ("라틴-1 보충", Source::Range(0xA1, 0xFF)),
    ("그리스 문자", Source::Range(0x391, 0x3C9)),
    ("키릴 문자", Source::Range(0x401, 0x451)),
    ("일반 구두점", Source::Range(0x2010, 0x205E)),
    ("통화 기호", Source::Range(0x20A0, 0x20C0)),
    ("문자 모양 기호", Source::Range(0x2100, 0x214F)),
    ("숫자 형태", Source::Range(0x2150, 0x218B)),
    ("화살표", Source::Range(0x2190, 0x21FF)),
    ("수학 연산자", Source::Range(0x2200, 0x22FF)),
    ("기타 기술 기호", Source::Range(0x2300, 0x23FF)),
    ("괄호 영숫자", Source::Range(0x2460, 0x24FF)),
    ("상자 그리기", Source::Range(0x2500, 0x257F)),
    ("블록 요소", Source::Range(0x2580, 0x259F)),
    ("도형", Source::Range(0x25A0, 0x25FF)),
    ("기타 기호", Source::Range(0x2600, 0x26FF)),
    ("딩뱃", Source::Range(0x2701, 0x27BF)),
    ("CJK 기호 및 구두점", Source::Range(0x3001, 0x303F)),
    ("히라가나", Source::Range(0x3041, 0x3096)),
    ("가타카나", Source::Range(0x30A1, 0x30FA)),
    ("한글 호환 자모", Source::Range(0x3131, 0x318E)),
    ("괄호 CJK 문자", Source::Range(0x3200, 0x32FF)),
    ("CJK 호환", Source::Range(0x3300, 0x33FF)),
    ("전각 형태", Source::Range(0xFF01, 0xFF5E)),
];

const TABS: &[&str] = &["사용자 문자표", "유니코드 문자표", "한글(HNC) 문자표", "완성형(KS) 문자표"];

fn categories(tab: usize) -> &'static [Category] {
    if tab == 1 { UNICODE } else { KS }
}

/// The character Hangul shows beside a category name; the first visible one where it shows no other.
fn sample(name: &str, source: &Source) -> char {
    match name {
        "기호1" => '※',
        "기호2" => '㉾',
        "영어/숫자" => 'Ａ',
        "선문자" => '┼',
        "단위기호" => '㎠',
        "러시아어" => 'Ж',
        "분수/첨자" => '⅔',
        "그리스어" => 'α',
        _ => characters(source).into_iter().find(|ch| !ch.is_whitespace()).unwrap_or(' '),
    }
}

fn characters(source: &Source) -> Vec<char> {
    match *source {
        Source::Text(text) => text.chars().collect(),
        Source::Range(start, end) => (start..=end).filter_map(char::from_u32).collect(),
    }
}

static LAYOUT: Layout = Layout {
    width: 845,
    height: 597,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 30, y: 11, labels: TABS }, Decor::Frame([16, 41, 726, 470])],
};

static CONTROLS: [Control; 15] = [
    c(INSERT, Kind::DefaultButton, [754, 12, 80, 27], "넣기(&D)"),
    c(CLOSE, Kind::Button, [754, 47, 80, 27], "닫기"),
    c(0, Kind::Label, [33, 59, 80, 20], "문자 영역"),
    c(CATEGORY, Kind::List, [34, 90, 181, 402], ""),
    c(0, Kind::Label, [222, 59, 80, 20], "문자 선택"),
    c(0, Kind::LabelRight, [540, 59, 78, 20], "유니코드"),
    Control { enabled: false, ..field(CODE, [630, 61, 90, 18], "") },
    c(GRID, Kind::OwnerStatic, [222, 89, 503, 335], ""),
    c(0, Kind::Label, [222, 432, 120, 20], "최근 사용한 문자"),
    c(RECENT, Kind::OwnerStatic, [222, 459, 503, 36], ""),
    c(0, Kind::Label, [16, 524, 52, 20], "입력 문자"),
    field(INPUT, [74, 524, 573, 18], ""),
    c(CHOOSE, Kind::Button, [655, 520, 34, 26], "선택"),
    c(REGISTER, Kind::Button, [694, 520, 46, 26], "등록..."),
    c(ZOOM, Kind::Check, [211, 554, 120, 20], "선택 문자 확대"),
];

thread_local! {
    static RECENTLY_USED: RefCell<Vec<char>> = const { RefCell::new(Vec::new()) };
    // The last tab and category, so the table reopens where it was left, as Hangul's does.
    static LAST: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

struct State {
    tab: Cell<usize>,
    category: Cell<usize>,
    chars: RefCell<Vec<char>>,
    selected: Cell<usize>,
    scroll: Cell<usize>,
    result: RefCell<Option<String>>,
    /// What 등록 saved, the last category of 사용자 문자표 while there is any.
    registered: RefCell<Vec<char>>,
}

/// Shows 문자표 and returns the text to insert on 넣기, or None on 닫기.
pub(crate) fn choose_characters(owner: HWND) -> Option<String> {
    let (tab, category) = LAST.get();
    let state = State {
        tab: Cell::new(tab),
        category: Cell::new(category),
        chars: RefCell::new(Vec::new()),
        selected: Cell::new(0),
        scroll: Cell::new(0),
        result: RefCell::new(None),
        registered: RefCell::new(crate::phrases::load_symbols()),
    };
    let template = hd::template("문자표", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    LAST.set((state.tab.get(), state.category.get()));
    let result = state.result.into_inner().filter(|text| !text.is_empty());
    if let Some(text) = &result {
        remember(text);
    }
    result
}

fn remember(text: &str) {
    RECENTLY_USED.with_borrow_mut(|recent| {
        for ch in text.chars().rev() {
            recent.retain(|&used| used != ch);
            recent.insert(0, ch);
        }
        recent.truncate(RECENT_LIMIT);
    });
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn repaint(window: HWND, id: u16) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { InvalidateRect(Some(control), None, true) };
    }
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn get_text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn fill_categories(window: HWND, state: &State) {
    let Some(list) = item(window, CATEGORY) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (name, source) in categories(state.tab.get()) {
        let sample = sample(name, source);
        let row: Vec<u16> = format!("{sample}   {name}").encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
    }
    let mut count = categories(state.tab.get()).len();
    if let (0, Some(first)) = (state.tab.get(), state.registered.borrow().first()) {
        let row: Vec<u16> = format!("{first}   {REGISTERED}").encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
        count += 1;
    }
    if state.category.get() >= count {
        state.category.set(0);
    }
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(state.category.get())), None) };
    show_category(window, state);
}

fn show_category(window: HWND, state: &State) {
    // The row past the built-in categories is 사용자 등록 문자.
    let chars = match categories(state.tab.get()).get(state.category.get()) {
        Some((_, source)) => characters(source),
        None => state.registered.borrow().clone(),
    };
    *state.chars.borrow_mut() = chars;
    state.selected.set(0);
    state.scroll.set(0);
    show_code(window, state);
    repaint(window, GRID);
}

fn show_code(window: HWND, state: &State) {
    let code = state.chars.borrow().get(state.selected.get()).map(|&ch| format!("{:04X}", u32::from(ch)));
    set_text(window, CODE, code.as_deref().unwrap_or(""));
}

fn visible_rows(window: HWND) -> usize {
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let cell = CELL * dpi / 96;
    let mut rect = RECT::default();
    if let Some(grid) = item(window, GRID) {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(grid, &mut rect) };
    }
    ((rect.bottom - rect.top) / cell.max(1)).max(1) as usize
}

/// The grid cell under the cursor, as an index into the current category.
fn cell_under_cursor(window: HWND, id: u16, state: &State) -> Option<usize> {
    let control = item(window, id)?;
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.ok()?;
    let _ = unsafe { ScreenToClient(control, &mut point) };
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let cell = CELL * dpi / 96;
    let column = (point.x / cell) as usize;
    if column >= COLUMNS || point.x < 0 || point.y < 0 {
        return None;
    }
    let row = (point.y / cell) as usize;
    if id == RECENT {
        return (row == 0).then_some(column);
    }
    let index = (row + state.scroll.get()) * COLUMNS + column;
    (index < state.chars.borrow().len()).then_some(index)
}

fn append_input(window: HWND, ch: char) {
    let mut text = get_text(window, INPUT);
    text.push(ch);
    set_text(window, INPUT, &text);
}

fn glyph_font(window: HWND, size: i32) -> windows::Win32::Graphics::Gdi::HFONT {
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let mut font = LOGFONTW { lfHeight: -(size * dpi / 96), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    unsafe { CreateFontIndirectW(&font) }
}

fn draw(window: HWND, item: &DRAWITEMSTRUCT, state: &State) -> bool {
    let id = item.CtlID as u16;
    if id != GRID && id != RECENT {
        return false;
    }
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let cell = CELL * dpi / 96;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreatePen(PS_SOLID, 1, COLORREF(0x00D9_D9D9));
        let frame = CreatePen(PS_SOLID, 1, COLORREF(0x00C9_C9C9));
        let selected = CreateSolidBrush(COLORREF(0x00D9_8662));
        let font = glyph_font(window, 16);
        let old_font = SelectObject(hdc, HGDIOBJ(font.0));
        let old_pen = SelectObject(hdc, HGDIOBJ(frame.0));
        SetBkMode(hdc, TRANSPARENT);
        // Light outer frame.
        let _ = MoveToEx(hdc, rect.left, rect.top, None);
        let _ = LineTo(hdc, rect.right - 1, rect.top);
        let _ = LineTo(hdc, rect.right - 1, rect.bottom - 1);
        let _ = LineTo(hdc, rect.left, rect.bottom - 1);
        let _ = LineTo(hdc, rect.left, rect.top);
        let recent = RECENTLY_USED.with_borrow(Clone::clone);
        let (glyphs, first, chosen): (Vec<char>, usize, Option<usize>) = if id == GRID {
            let chars = state.chars.borrow();
            let first = state.scroll.get() * COLUMNS;
            (chars.clone(), first, Some(state.selected.get()))
        } else {
            (recent, 0, None)
        };
        if id == RECENT && glyphs.is_empty() {
            SetTextColor(hdc, COLORREF(0x00AA_AAAA));
            let mut text: Vec<u16> = "최근 목록 없음".encode_utf16().collect();
            let mut area = rect;
            SelectObject(hdc, HGDIOBJ(old_font.0));
            DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        } else {
            let rows = if id == GRID { ((rect.bottom - rect.top) / cell) as usize } else { 1 };
            let top = if id == GRID { rect.top } else { rect.top + (rect.bottom - rect.top - cell) / 2 };
            SelectObject(hdc, HGDIOBJ(edge.0));
            for (offset, &ch) in glyphs.iter().enumerate().skip(first).take(rows * COLUMNS) {
                let slot = (offset - first) as i32;
                let left = rect.left + (slot % COLUMNS as i32) * cell;
                let cell_top = top + (slot / COLUMNS as i32) * cell;
                let mut area = RECT { left, top: cell_top, right: left + cell + 1, bottom: cell_top + cell + 1 };
                if chosen == Some(offset) {
                    FillRect(hdc, &RECT { left: left + 1, top: cell_top + 1, right: left + cell, bottom: cell_top + cell }, selected);
                    SetTextColor(hdc, COLORREF(0x00FF_FFFF));
                } else {
                    SetTextColor(hdc, COLORREF(0x0022_2222));
                }
                let _ = MoveToEx(hdc, area.right - 1, area.top, None);
                let _ = LineTo(hdc, area.right - 1, area.bottom - 1);
                let _ = LineTo(hdc, area.left - 1, area.bottom - 1);
                let mut text: Vec<u16> = ch.to_string().encode_utf16().collect();
                DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            }
            if let Some(offset) = chosen.filter(|&offset| id == GRID && zoomed(window) && offset >= first && offset < first + rows * COLUMNS) {
                // 선택 문자 확대 shows the chosen character at twice the size over its neighbours.
                let slot = (offset - first) as i32;
                let size = cell * 2;
                let left = (rect.left + (slot % COLUMNS as i32) * cell - cell / 2).clamp(rect.left, rect.right - size - 1);
                let cell_top = (top + (slot / COLUMNS as i32) * cell - cell / 2).clamp(rect.top, rect.bottom - size - 1);
                let mut area = RECT { left, top: cell_top, right: left + size + 1, bottom: cell_top + size + 1 };
                FillRect(hdc, &area, selected);
                let large = glyph_font(window, 34);
                let small = SelectObject(hdc, HGDIOBJ(large.0));
                SetTextColor(hdc, COLORREF(0x00FF_FFFF));
                let mut text: Vec<u16> = glyphs[offset].to_string().encode_utf16().collect();
                DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                SelectObject(hdc, small);
                let _ = DeleteObject(HGDIOBJ(large.0));
            }
        }
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let _ = DeleteObject(HGDIOBJ(frame.0));
        let _ = DeleteObject(HGDIOBJ(selected.0));
    }
    true
}

fn zoomed(window: HWND) -> bool {
    item(window, ZOOM).is_some_and(|control| unsafe { SendMessageW(control, BM_GETCHECK, None, None) }.0 == 1)
}

fn select(window: HWND, state: &State, index: usize) {
    state.selected.set(index);
    show_code(window, state);
    repaint(window, GRID);
}

/// `existing` with the characters of `text` it does not hold yet, in typing order.
fn with_registered(existing: &[char], text: &str) -> Vec<char> {
    let mut all = existing.to_vec();
    for ch in text.chars().filter(|ch| !ch.is_control() && !ch.is_whitespace()) {
        if !all.contains(&ch) {
            all.push(ch);
        }
    }
    all
}

/// 등록: saves 입력 문자 (or the selected character) into 사용자 등록 문자 and shows that category.
fn register(window: HWND, state: &State) {
    let typed = get_text(window, INPUT);
    let text = if typed.trim().is_empty() {
        state.chars.borrow().get(state.selected.get()).map(char::to_string).unwrap_or_default()
    } else {
        typed
    };
    let all = with_registered(&state.registered.borrow(), &text);
    if all.is_empty() || (all.len() != state.registered.borrow().len() && !crate::phrases::save_symbols(&all)) {
        return;
    }
    *state.registered.borrow_mut() = all;
    state.tab.set(0);
    state.category.set(KS.len());
    hd::set_active_tab(window, 0);
    fill_categories(window, state);
}

fn insert(window: HWND, state: &State) {
    let typed = get_text(window, INPUT);
    let text = if typed.is_empty() {
        state.chars.borrow().get(state.selected.get()).map(char::to_string).unwrap_or_default()
    } else {
        typed
    };
    *state.result.borrow_mut() = Some(text);
    let _ = unsafe { EndDialog(window, INSERT as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            hd::set_active_tab(window, state.tab.get());
            fill_categories(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw(window, item, state) {
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                state.category.set(0);
                hd::set_active_tab(window, tab);
                fill_categories(window, state);
            }
            1
        }
        WM_MOUSEWHEEL => {
            // Scroll the grid three rows per notch when the category does not fit.
            let delta = (word.0 >> 16) as i16 as i32;
            let rows = state.chars.borrow().len().div_ceil(COLUMNS);
            let limit = rows.saturating_sub(visible_rows(window));
            let step = if delta > 0 { -3 } else { 3 };
            let next = (state.scroll.get() as i32 + step).clamp(0, limit as i32) as usize;
            if next != state.scroll.get() {
                state.scroll.set(next);
                repaint(window, GRID);
            }
            1
        }
        WM_COMMAND => {
            let id = word.0 as u16;
            let code = (word.0 >> 16) as u16;
            match (id, code) {
                (CLOSE, 0) => {
                    let _ = unsafe { EndDialog(window, CLOSE as isize) };
                }
                (INSERT, 0) => insert(window, state),
                (ZOOM, 0) => repaint(window, GRID),
                (REGISTER, 0) => register(window, state),
                (CHOOSE, 0) => {
                    if let Some(&ch) = state.chars.borrow().get(state.selected.get()) {
                        append_input(window, ch);
                    }
                }
                // LBN_SELCHANGE
                (CATEGORY, 1) => {
                    if let Some(list) = item(window, CATEGORY) {
                        let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                        if row >= 0 {
                            state.category.set(row as usize);
                            show_category(window, state);
                        }
                    }
                }
                // STN_CLICKED selects; STN_DBLCLK also adds the character to 입력 문자.
                (GRID, 0 | 1) => {
                    if let Some(index) = cell_under_cursor(window, GRID, state) {
                        select(window, state, index);
                        if code == 1 {
                            let ch = state.chars.borrow()[index];
                            append_input(window, ch);
                        }
                    }
                }
                (RECENT, 0 | 1) => {
                    if let Some(index) = cell_under_cursor(window, RECENT, state) {
                        if let Some(ch) = RECENTLY_USED.with_borrow(|recent| recent.get(index).copied()) {
                            append_input(window, ch);
                        }
                    }
                }
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registering_keeps_each_character_once_in_typing_order() {
        assert_eq!(with_registered(&['※'], "★ ※	☆★"), vec!['※', '★', '☆']);
        assert!(with_registered(&[], " 
").is_empty());
    }

    #[test]
    fn every_category_has_visible_distinct_characters() {
        for (name, source) in KS.iter().chain(UNICODE) {
            let chars = characters(source);
            assert!(!chars.is_empty(), "{name}");
            assert!(chars.iter().all(|ch| !ch.is_control()), "{name}");
        }
        assert_eq!(characters(&KS[3].1).first(), Some(&'ㄱ'));
        assert_eq!(categories(1).len(), UNICODE.len());
        assert_eq!(categories(3).len(), KS.len());
    }

    #[test]
    fn recent_characters_move_to_the_front_without_repeats() {
        remember("ab");
        remember("ca");
        RECENTLY_USED.with_borrow(|recent| assert_eq!(&recent[..3], &['c', 'a', 'b']));
    }
}
