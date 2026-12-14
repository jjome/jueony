use super::*;
use crate::{profile_directory::MACRO_TEST_PROFILE, tsf::KeyboardTestObservation};
use jueony_editor_native::{
    CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, DocumentSourceLocation, Paragraph,
    ReplaceCellText, ReplaceText, TextRange, open,
};
use std::time::Duration;
use windows::Win32::{
    Foundation::HANDLE,
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::{
        Input::KeyboardAndMouse::{
            GetActiveWindow, GetKeyboardLayout, GetKeyboardState, MAPVK_VK_TO_VSC, MapVirtualKeyW,
            SetKeyboardState, VIRTUAL_KEY, VK_A, VK_G, VK_HANGUL, VK_K, VK_MENU, VK_R, VK_S, VK_SPACE,
        },
        TextServices::{
            CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD, ITfInputProcessorProfileMgr,
            TF_CONVERSIONMODE_NATIVE, TF_INPUTPROCESSORPROFILE, TF_PROFILETYPE_INPUTPROCESSOR,
        },
        WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId, PM_REMOVE, PeekMessageW, SW_SHOW, SendMessageW,
            WM_KEYUP, WM_QUIT,
        },
    },
};
use windows::core::GUID;

const MICROSOFT_KOREAN: GUID = GUID::from_u128(0xa028ae76_01b1_46c2_99c4_acd9858ae02f);
const MICROSOFT_KOREAN_STANDARD: GUID = GUID::from_u128(0xb5fe1f02_d5f2_4445_9c03_c568f23c99a1);
const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const BODY_TEXT: &str = "한🙂글";
const FIRST_TEXT: &str = "첫🙂셀";
const SECOND_TEXT: &str = "이웃";
const DESKTOP_PREFIX: &str = "Jueony-NR04-";
const DESKTOP_READOBJECTS: u32 = 0x0001;
const UOI_NAME: i32 = 2;

windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
windows::core::link!("user32.dll" "system" fn GetProcessWindowStation() -> HANDLE);
windows::core::link!("user32.dll" "system" fn OpenInputDesktop(flags: u32, inherit: windows::core::BOOL, access: u32) -> HANDLE);
windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
windows::core::link!("user32.dll" "system" fn GetUserObjectInformationW(
    handle: HANDLE, index: i32, information: *mut std::ffi::c_void, length: u32, needed: *mut u32,
) -> windows::core::BOOL);

struct DesktopScope {
    private: String,
    active: String,
}

impl DesktopScope {
    fn from_launcher() -> Self {
        assert_eq!(std::env::var("JUEONY_NR04_PRIVATE_TSF").as_deref(), Ok("1"),
            "launch only through the approved private desktop runner");
        let private = std::env::var("JUEONY_NR04_PRIVATE_DESKTOP").unwrap();
        let original = std::env::var("JUEONY_NR04_ORIGINAL_DESKTOP").unwrap();
        let active = match std::env::var("JUEONY_NR04_VISIBLE_SWITCH").as_deref() {
            Ok("0") => original.clone(),
            Ok("1") => private.clone(),
            _ => panic!("private desktop launch mode required"),
        };
        let suffix = private.strip_prefix(DESKTOP_PREFIX).unwrap_or_default();
        assert!(suffix.len() == 32 && suffix.bytes().all(|value| value.is_ascii_hexdigit())
            && !original.is_empty() && !original.eq_ignore_ascii_case(&private));
        let scope = Self { private, active };
        assert!(scope.current(), "current thread or input desktop does not match the guarded private launch");
        scope
    }

    fn current(&self) -> bool {
        let station = unsafe { GetProcessWindowStation() };
        let thread = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        if !user_object_name(station).is_some_and(|name| name.eq_ignore_ascii_case("WinSta0"))
            || user_object_name(thread).as_deref() != Some(self.private.as_str())
        {
            return false;
        }
        let input = unsafe { OpenInputDesktop(0, false.into(), DESKTOP_READOBJECTS) };
        if input.is_invalid() { return false; }
        let active = user_object_name(input);
        let closed = unsafe { CloseDesktop(input) }.as_bool();
        closed && active.as_deref() == Some(self.active.as_str())
    }

    fn requires_foreground(&self) -> bool { self.active == self.private }
}

fn user_object_name(handle: HANDLE) -> Option<String> {
    if handle.is_invalid() { return None; }
    let mut units = [0u16; 128];
    let mut needed = 0;
    if !unsafe { GetUserObjectInformationW(handle, UOI_NAME, units.as_mut_ptr().cast(),
        std::mem::size_of_val(&units) as u32, &mut needed) }.as_bool()
    {
        return None;
    }
    let end = units.iter().position(|&unit| unit == 0)?;
    String::from_utf16(&units[..end]).ok()
}

#[test]
#[ignore = "requires the private Windows desktop launcher and active Microsoft Korean two-set IME"]
fn native_microsoft_korean_ime_body_and_cell_roundtrip() {
    assert_eq!(std::env::var("JUEONY_NR04_PRIVATE_TSF").as_deref(), Ok("1"));
    let proof_log = PathBuf::from(std::env::var_os("JUEONY_NR04_PROOF_LOG").unwrap());
    let _log = ProofLog::open(&proof_log);
    let desktop = DesktopScope::from_launcher();
    let temp = tempfile::tempdir().unwrap();
    MACRO_TEST_PROFILE.set(Some(temp.path().to_owned()));
    let _apartment = crate::file_dialog::DialogApartment::enter().unwrap();
    configure_dpi().unwrap();
    let window = Window::create().unwrap();
    window.state.enable_document_tabs(window.hwnd).unwrap();
    unsafe { let _ = SetWindowTextW(window.hwnd, w!("Jueony NR-04 Microsoft Korean IME verification")); }
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
    unsafe { let _ = SetActiveWindow(window.hwnd); let _ = SetFocus(Some(window.hwnd)); }
    window.draw_initial_frame().unwrap();

    let gate = OwnedIme {
        window: &window,
        profiles: unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }.unwrap(),
        restore_hangul: Cell::new(false),
        desktop,
        proof_log: &proof_log,
    };
    gate.pump(180);
    gate.assert_input_owner();
    let initial = gate.observe_keyboard("before initial Dubeolsik probe");
    assert!(initial.thread_focus == Some(true) && initial.document_focus
        && initial.foreground == Some(MICROSOFT_KOREAN),
        "the selected Microsoft Korean profile has no foreground TSF sink or owns no focused document on this desktop");
    if hangul_mode(&initial) == Some(false) {
        gate.switch_mode();
    }
    let scratch = gate.snapshot();
    assert!(scratch.4.is_empty());
    gate.sequence(&[VK_R, VK_K]);
    gate.observe_keyboard("after directed r/k");
    gate.assert_preedit("가", &scratch);
    gate.tap(VK_ESCAPE);
    gate.observe_keyboard("after directed Escape");
    gate.assert_cancelled(&scratch);
    gate.record("directed virtual keys reached the real Microsoft 0412 keyboard TIP; Dubeolsik r/k preedit confirmed");

    for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        exercise_format(&gate, temp.path(), ext, format, &scratch.4);
    }
    if gate.restore_hangul.get() {
        gate.switch_mode();
    }
    gate.record("PASS: directed private-window Microsoft TIP, HWP and HWPX");
    drop(gate);
    drop(window);
    MACRO_TEST_PROFILE.take();
}

fn exercise_format(gate: &OwnedIme<'_>, scratch: &Path, ext: &str, format: DocumentFormat, blank: &str) {
    let state = &gate.window.state;
    let hwnd = gate.window.hwnd;
    let mut editor = open();
    let empty = editor.create_document().unwrap();
    let start = TextPosition { paragraph: BODY, byte: 0 };
    let body = editor.replace_text(ReplaceText {
        version: empty, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT,
    }).unwrap();
    let table_version = editor.insert_table(body, TextPosition { byte: BODY_TEXT.len(), ..start }, 2, 2).unwrap();
    let table = (0..3).find_map(|index| editor.tables(table_version, Paragraph { index, ..BODY }).ok()?.first().copied()).unwrap();
    let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let second = CellParagraph { column: 1, ..first };
    let neighbor = CellParagraph { row: 1, ..first };
    let mut version = table_version;
    for (paragraph, text) in [(first, FIRST_TEXT), (second, SECOND_TEXT), (neighbor, "보존")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: text,
        }).unwrap().version;
    }
    let source = scratch.join(format!("nr04-microsoft-ime-source.{ext}"));
    let bytes = editor.encode_document(version, format).unwrap();
    std::fs::write(&source, &bytes).unwrap();
    let model = editor.open_file(source.clone()).unwrap();
    assert!(state.create_document_tab(hwnd, Some(source.clone())));
    let tab = state.active_document_tab().unwrap();
    gate.window.draw_initial_frame().unwrap();
    gate.click(editor.caret_rect(model, TextPosition { byte: "한🙂".len(), ..start }).unwrap());
    gate.keys(&[(VK_SHIFT, false), (VK_LEFT, false), (VK_LEFT, true), (VK_SHIFT, true)]);
    let reversed = gate.snapshot();
    assert_eq!((reversed.1, reversed.2, reversed.3, reversed.4.as_str()),
        (DocumentSourceLocation::Body(BODY), "한".len(), Some("한🙂".len()), BODY_TEXT));
    gate.sequence(&[VK_R, VK_K]);
    gate.assert_preedit("한가글", &reversed);
    gate.tap(VK_ESCAPE);
    gate.assert_cancelled(&reversed);
    gate.record(&format!("{ext}: Escape preserved reversed Unicode selection and document revision"));

    gate.sequence(&[VK_R, VK_K]);
    gate.assert_preedit("한가글", &reversed);
    gate.tap(VK_SPACE);
    gate.assert_ready();
    assert_eq!(gate.snapshot().4, "한가 글");
    assert!(gate.snapshot().0.revision > reversed.0.revision);
    let restore_mode = gate.restore_hangul.get();
    gate.switch_mode();
    gate.tap(VK_A);
    gate.assert_ready();
    assert_eq!(gate.snapshot().4, "한가 a글");
    gate.switch_mode();
    assert_eq!(gate.restore_hangul.get(), restore_mode);
    gate.record(&format!("{ext}: composing edit committed once and 한/영 accepted one direct Latin key"));

    let first_at = editor.cell_caret_rect(model, CellTextPosition { paragraph: first, byte: "첫🙂".len() }).unwrap();
    let second_at = editor.cell_caret_rect(model, CellTextPosition { paragraph: second, byte: SECOND_TEXT.len() }).unwrap();
    gate.click(first_at);
    let first_before = gate.snapshot();
    assert_eq!((first_before.1, first_before.2, first_before.4.as_str()),
        (DocumentSourceLocation::Cell(first), "첫🙂".len(), FIRST_TEXT));
    gate.sequence(&[VK_G, VK_K, VK_S]);
    gate.assert_preedit("첫🙂한셀", &first_before);
    gate.click(second_at);
    gate.assert_preedit("첫🙂한셀", &first_before);
    gate.tap(VK_ESCAPE);
    gate.assert_cancelled(&first_before);
    gate.click(second_at);
    let second_before = gate.snapshot();
    assert_eq!((second_before.1, second_before.2, second_before.4.as_str()),
        (DocumentSourceLocation::Cell(second), SECOND_TEXT.len(), SECOND_TEXT));
    gate.sequence(&[VK_R, VK_K]);
    gate.assert_preedit("이웃가", &second_before);
    gate.tap(VK_SPACE);
    gate.assert_ready();
    assert_eq!(gate.snapshot().4, "이웃가 ");

    // A freshly created scratch tab has no relationship to this document's TSF store.
    assert!(state.create_document_tab(hwnd, None));
    let parked = state.active_document_tab().unwrap();
    gate.assert_input_owner();
    assert_ne!(parked, tab);
    assert_eq!(gate.snapshot().4, blank);
    gate.keys(&[(VK_CONTROL, false), (VK_SHIFT, false), (VK_TAB, false),
        (VK_TAB, true), (VK_SHIFT, true), (VK_CONTROL, true)]);
    assert_eq!(state.active_document_tab(), Some(tab));
    gate.assert_ready();
    assert_eq!(gate.snapshot().1, DocumentSourceLocation::Cell(second));
    assert_eq!(gate.snapshot().4, "이웃가 ");
    let saved = scratch.join(format!("nr04-microsoft-ime-result.{ext}"));
    state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
    let reopened = editor.open_file(saved).unwrap();
    assert_eq!(editor.paragraph(reopened, BODY), Ok("한가 a글"));
    assert_eq!(editor.cell_paragraph(reopened, first), Ok(FIRST_TEXT));
    assert_eq!(editor.cell_paragraph(reopened, second), Ok("이웃가 "));
    assert_eq!(editor.cell_paragraph(reopened, neighbor), Ok("보존"));
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    gate.record(&format!("{ext}: same-tab cell input restored after directed Ctrl+Shift+Tab; reopened document and source verified"));
}

type Snapshot = (DocumentVersion, DocumentSourceLocation, usize, Option<usize>, String);

fn hangul_mode(state: &KeyboardTestObservation) -> Option<bool> {
    if state.open == Some(0) {
        Some(false)
    } else {
        state.conversion.map(|flags| flags & TF_CONVERSIONMODE_NATIVE != 0)
    }
}

struct OwnedIme<'a> {
    window: &'a Window,
    profiles: ITfInputProcessorProfileMgr,
    restore_hangul: Cell<bool>,
    desktop: DesktopScope,
    proof_log: &'a Path,
}

impl OwnedIme<'_> {
    fn canvas_is_owned(&self) -> bool {
        let hwnd = self.window.hwnd;
        let mut process = 0;
        let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)) };
        self.desktop.current() && process == std::process::id() && thread == unsafe { GetCurrentThreadId() }
            && unsafe { GetActiveWindow() } == hwnd && unsafe { GetFocus() } == hwnd
            && (!self.desktop.requires_foreground() || unsafe { GetForegroundWindow() } == hwnd)
    }

    fn input_is_owned(&self) -> bool {
        if !self.canvas_is_owned() || unsafe { GetKeyboardLayout(0) }.0.addr() & 0xffff != 0x0412 {
            return false;
        }
        let mut profile = TF_INPUTPROCESSORPROFILE::default();
        unsafe { self.profiles.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile) }.is_ok()
            && profile.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR && profile.langid == 0x0412
            && profile.clsid == MICROSOFT_KOREAN && profile.guidProfile == MICROSOFT_KOREAN_STANDARD
            && self.canvas_is_owned()
    }

    fn assert_input_owner(&self) {
        assert!(self.input_is_owned(),
            "guarded private desktop, PID/thread/canvas focus, or actual Microsoft 0412 TIP proof failed");
    }

    fn dispatch_owned_keys(&self, keys: &[(VIRTUAL_KEY, bool)]) -> bool {
        if !self.input_is_owned() {
            return false;
        }
        let mut snapshot = [0; 256];
        if unsafe { GetKeyboardState(&mut snapshot) }.is_err()
            || [VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|key| snapshot[usize::from(key.0)] & 0x80 != 0)
        {
            return false;
        }
        let saved = KeyboardState(snapshot);
        for &(key, up) in keys {
            if !self.canvas_is_owned() {
                return false;
            }
            let index = usize::from(key.0);
            let previous = snapshot[index] & 0x80 != 0;
            snapshot[index] = snapshot[index] & 0x01 | if up { 0 } else { 0x80 };
            if unsafe { SetKeyboardState(&snapshot) }.is_err() {
                return false;
            }
            let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } & 0xff;
            self.window.dispatch_message(&MSG {
                hwnd: self.window.hwnd,
                message: if up { WM_KEYUP } else { WM_KEYDOWN },
                wParam: WPARAM(index),
                lParam: LPARAM(1 | ((scan as isize) << 16) | (isize::from(previous) << 30) | (isize::from(up) << 31)),
                ..MSG::default()
            });
        }
        drop(saved);
        true
    }

    fn keys(&self, keys: &[(VIRTUAL_KEY, bool)]) {
        assert!(self.dispatch_owned_keys(keys), "the directed keys were not routed to the owned test canvas");
        self.pump(160);
        self.assert_input_owner();
    }

    fn tap(&self, key: VIRTUAL_KEY) {
        self.keys(&[(key, false), (key, true)]);
    }

    fn sequence(&self, keys: &[VIRTUAL_KEY]) {
        for &key in keys { self.tap(key); }
    }

    fn switch_mode(&self) {
        let before = self.observe_keyboard("before directed 한/영 key");
        let starting = hangul_mode(&before).expect("Microsoft TIP did not expose its conversion mode");
        assert!(self.dispatch_owned_keys(&[(VK_HANGUL, false), (VK_HANGUL, true)]), "한/영 key was not routed");
        self.pump(160);
        self.assert_input_owner();
        let after = self.observe_keyboard("after directed 한/영 key");
        assert_eq!(hangul_mode(&after), Some(!starting), "the targeted 한/영 key did not change the private TSF conversion mode");
        self.restore_hangul.set(!self.restore_hangul.get());
    }

    fn pump(&self, milliseconds: u64) {
        let deadline = Instant::now() + Duration::from_millis(milliseconds);
        let mut message = MSG::default();
        while Instant::now() < deadline {
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                assert_ne!(message.message, WM_QUIT, "the owned test application closed");
                self.window.dispatch_message(&message);
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn click(&self, caret: BodyCaretRect) {
        self.assert_input_owner();
        let hwnd = self.window.hwnd;
        let state = &self.window.state;
        let (width, height) = state.document_viewport(hwnd).unwrap();
        let view = state.view.get().page(width, height, state.preview.borrow().sheet());
        let scale = f64::from(dpi(hwnd)) / 96.0;
        let x = (f64::from(view.left) + caret.x * f64::from(view.zoom)) * scale
            + f64::from(state.document_client_left(hwnd));
        let y = (f64::from(view.top) + (caret.y + caret.height / 2.0) * f64::from(view.zoom)) * scale;
        let point = LPARAM(((y.round() as isize + state.tab_height.get() as isize) << 16) | (x.round() as isize & 0xffff));
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_LBUTTON)), Some(point));
            SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
        }
        self.pump(90);
    }

    fn snapshot(&self) -> Snapshot {
        let preview = self.window.state.preview.borrow();
        let active = preview.text_snapshot().unwrap();
        (active.version, active.paragraph, active.caret, active.anchor, active.text.to_owned())
    }

    fn assert_preedit(&self, expected: &str, document: &Snapshot) {
        let state = &self.window.state;
        assert!(state.tsf_is_composing(), "real Microsoft Korean IME did not enter composition");
        assert_eq!(&self.snapshot(), document, "preedit mutated or moved the canonical document");
        let (staging, _) = state.tsf.borrow().as_ref().unwrap().staging_view();
        assert_eq!(String::from_utf16(&staging).unwrap(), expected, "actual Microsoft TIP preedit");
    }

    fn assert_cancelled(&self, document: &Snapshot) {
        self.assert_ready();
        assert_eq!(&self.snapshot(), document, "Escape must restore canonical selection and its direction");
        let state = self.window.state.tsf.borrow();
        let (units, selection) = state.as_ref().unwrap().staging_view();
        assert_eq!(String::from_utf16(&units).unwrap(), document.4, "Escape left stale TSF staging");
        let caret = document.4[..document.2].encode_utf16().count() as i32;
        let anchor = document.3.map_or(caret, |anchor| document.4[..anchor].encode_utf16().count() as i32);
        assert_eq!((selection.start, selection.end), (caret.min(anchor), caret.max(anchor)));
        if caret < anchor {
            assert_eq!(selection.active, crate::text_store::ActiveEnd::Start);
        }
    }

    fn assert_ready(&self) {
        assert!(self.window.state.document_read_input_ready(), "TSF sent an unfinished commit or lock");
        self.assert_input_owner();
    }

    fn observe_keyboard(&self, label: &str) -> KeyboardTestObservation {
        let state = self.window.state.tsf.borrow();
        let state = state.as_ref().expect("there is no native TSF session for the owned canvas");
        let observation = state.observe_keyboard_for_test();
        let (units, _) = state.staging_view();
        self.record(&format!("{label}: {observation:?}; staging={:?}", String::from_utf16(&units)));
        observation
    }

    fn record(&self, text: &str) { record_line(self.proof_log, text); }
}

impl Drop for OwnedIme<'_> {
    fn drop(&mut self) {
        if self.restore_hangul.get() {
            let _ = self.dispatch_owned_keys(&[(VK_HANGUL, false), (VK_HANGUL, true)]);
        }
    }
}

struct KeyboardState([u8; 256]);

impl Drop for KeyboardState {
    fn drop(&mut self) { let _ = unsafe { SetKeyboardState(&self.0) }; }
}

type PanicHook = Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static>;
struct ProofLog(Option<PanicHook>);

impl ProofLog {
    fn open(path: &Path) -> Self {
        assert!(path.is_absolute());
        std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
        let path = path.to_owned();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| record_line(&path, &info.to_string())));
        Self(Some(previous))
    }
}

impl Drop for ProofLog {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            std::panic::set_hook(self.0.take().unwrap());
        }
    }
}

fn record_line(path: &Path, text: &str) {
    use std::io::Write;

    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(path) {
        let _ = writeln!(file, "{text}");
    }
}
