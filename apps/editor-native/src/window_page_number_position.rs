use super::{FileCommand, HWND, PREVIOUS_KEY_STATE, WindowState, pressed, window_paragraph_tabs::FormattingTarget};
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
use jueony_editor_native::PageNumberLocation::{BottomCenter, TopCenter};
use std::time::{Duration, Instant};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetFocus, VK_CONTROL, VK_E, VK_I, VK_LCONTROL, VK_M, VK_MENU, VK_N, VK_P, VK_RCONTROL, VK_SHIFT, VK_T},
    WindowsAndMessaging::{KillTimer, MSG, SetTimer, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN},
};

pub(super) const PAGE_NUMBER_PREFIX_TIMER: usize = 3;
const PAGE_NUMBER_PREFIX_MS: u32 = 500;

pub(super) struct PageNumberPrefix {
    deadline: Instant,
    key_time: u32,
    target: FormattingTarget,
    action: Option<PrefixAction>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum PrefixAction {
    PageNumber,
    InsertTable,
    InsertFootnote,
    InsertEndnote,
    InsertPicture,
    InsertEquation,
    IgnoreTable,
}

impl PrefixAction {
    fn for_key(key: u16) -> Option<Self> {
        match key {
            key if key == VK_E.0 => Some(Self::InsertEndnote),
            key if key == VK_I.0 => Some(Self::InsertPicture),
            key if key == VK_M.0 => Some(Self::InsertEquation),
            key if key == VK_N.0 => Some(Self::InsertFootnote),
            key if key == VK_P.0 => Some(Self::PageNumber),
            key if key == VK_T.0 => Some(Self::InsertTable),
            _ => None,
        }
    }

    fn key(self) -> u16 {
        match self {
            Self::InsertFootnote => VK_N.0,
            Self::InsertEndnote => VK_E.0,
            Self::InsertPicture => VK_I.0,
            Self::InsertEquation => VK_M.0,
            Self::PageNumber => VK_P.0,
            Self::InsertTable | Self::IgnoreTable => VK_T.0,
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_page_number_prefix_test.rs"]
mod prefix_tests;

impl WindowState {
    pub(super) fn route_page_number_prefix(&self, hwnd: HWND, message: &MSG) -> bool {
        if message.hwnd != hwnd {
            return false;
        }
        let key = message.wParam.0 as u16;
        match message.message {
            WM_KEYDOWN => self.page_number_prefix_keydown(hwnd, key, message.lParam.0, message.time),
            WM_KEYUP => {
                if key == VK_N.0 {
                    self.page_number_prefix_key_held.set(false);
                }
                if self.page_number_prefix.borrow().as_ref().and_then(|prefix| prefix.action.map(PrefixAction::key)) != Some(key) {
                    return false;
                }
                if let Some(prefix) = self.page_number_prefix.take() {
                    self.finish_page_number_prefix(hwnd, prefix);
                }
                true
            }
            WM_SYSKEYDOWN => {
                self.cancel_page_number_prefix(hwnd);
                false
            }
            _ => false,
        }
    }

    fn page_number_prefix_keydown(&self, hwnd: HWND, key: u16, flags: isize, key_time: u32) -> bool {
        let repeated = flags & PREVIOUS_KEY_STATE != 0;
        if key == VK_N.0 {
            if !repeated {
                self.page_number_prefix_key_held.set(false);
            } else if self.page_number_prefix_key_held.get() {
                return true;
            }
        }
        let pending = self.page_number_prefix.take();
        if pending.is_none() && key != VK_N.0 {
            return false;
        }
        let control = pressed(VK_CONTROL.0);
        let shift = pressed(VK_SHIFT.0);
        let alt = pressed(VK_MENU.0) || flags & (1 << 29) != 0;
        let starts_prefix = key == VK_N.0 && control && !shift && !alt;

        if let Some(mut prefix) = pending {
            let action = PrefixAction::for_key(key);
            if let Some(chosen) = prefix.action {
                if key == chosen.key() && repeated && !control && !shift && !alt {
                    self.page_number_prefix.replace(Some(prefix));
                    return true;
                }
            } else if Self::page_number_prefix_key_expired(&prefix, key_time) {
                self.finish_page_number_prefix(hwnd, prefix);
                if !starts_prefix {
                    return false;
                }
            } else {
                if [VK_CONTROL.0, VK_LCONTROL.0, VK_RCONTROL.0].contains(&key) || (starts_prefix && repeated) {
                    self.page_number_prefix.replace(Some(prefix));
                    return starts_prefix;
                }
                if let Some(action) = action
                    && !control && !shift && !alt && !repeated
                {
                    let current = self.page_number_prefix_target_is_current(hwnd, &prefix.target);
                    let chosen = match action {
                        // The page-number route checks placement itself and explains why it cannot apply.
                        PrefixAction::PageNumber if current => Some(PrefixAction::PageNumber),
                        PrefixAction::InsertTable if current && self.body_insert_prefix_target_ready() => Some(PrefixAction::InsertTable),
                        PrefixAction::InsertFootnote if current && self.body_insert_prefix_target_ready() => Some(PrefixAction::InsertFootnote),
                        PrefixAction::InsertEndnote | PrefixAction::InsertPicture | PrefixAction::InsertEquation
                            if current && self.body_insert_prefix_target_ready() => Some(action),
                        PrefixAction::InsertTable => Some(PrefixAction::IgnoreTable),
                        _ => None,
                    };
                    if let Some(chosen) = chosen {
                        prefix.action = Some(chosen);
                        self.page_number_prefix.replace(Some(prefix));
                        let _ = unsafe { KillTimer(Some(hwnd), PAGE_NUMBER_PREFIX_TIMER) };
                        // Consume repeat messages before the dialog gets focus.
                        return true;
                    }
                }
            }
            let _ = unsafe { KillTimer(Some(hwnd), PAGE_NUMBER_PREFIX_TIMER) };
        }

        // Ctrl+N is the Hangul insert prefix wherever the body takes an insertion or a page number.
        // Page-number placement alone must not gate table, note, picture and equation insertion.
        if !starts_prefix || repeated || !self.page_number_prefix_ready(hwnd)
            || !self.drain_tsf(hwnd, false)
            || !(self.page_number_placement_ready() || self.body_insert_prefix_target_ready())
        {
            return false;
        }
        let Some(target) = self.capture_formatting_target(hwnd) else { return false };
        let deadline = Instant::now() + Duration::from_millis(u64::from(PAGE_NUMBER_PREFIX_MS));
        if unsafe { SetTimer(Some(hwnd), PAGE_NUMBER_PREFIX_TIMER, PAGE_NUMBER_PREFIX_MS, None) } == 0 {
            return false;
        }
        self.page_number_prefix.replace(Some(PageNumberPrefix { deadline, key_time, target, action: None }));
        self.page_number_prefix_key_held.set(true);
        true
    }

    fn page_number_prefix_key_expired(prefix: &PageNumberPrefix, key_time: u32) -> bool {
        if prefix.key_time == 0 || key_time == 0 {
            return Instant::now() >= prefix.deadline;
        }
        key_time.wrapping_sub(prefix.key_time) >= PAGE_NUMBER_PREFIX_MS
    }

    fn page_number_prefix_ready(&self, hwnd: HWND) -> bool {
        (unsafe { GetFocus() == hwnd })
            && !self.file_prompt.get() && !self.tsf_is_composing() && self.rectangle_caret.get().is_none()
            && self.group_text_highlight.borrow().is_none() && self.paint_error.get().is_none()
            && !self.find_dialog_is_open()
    }

    fn page_number_prefix_target_is_current(&self, hwnd: HWND, target: &FormattingTarget) -> bool {
        self.page_number_prefix_ready(hwnd)
            && self.preview.try_borrow().is_ok_and(|preview| self.formatting_target_matches(&preview, target))
    }

    fn page_number_placement_ready(&self) -> bool {
        self.preview.try_borrow().is_ok_and(|preview| preview.current_page_number_placement().is_ok())
    }

    fn body_insert_prefix_target_ready(&self) -> bool {
        self.active_document_allows_cell_edit()
            && self.preview.try_borrow().is_ok_and(|preview| preview.body_insertion().is_ok())
    }

    pub(super) fn cancel_page_number_prefix(&self, hwnd: HWND) {
        if self.page_number_prefix.take().is_some() {
            let _ = unsafe { KillTimer(Some(hwnd), PAGE_NUMBER_PREFIX_TIMER) };
        }
    }

    pub(super) fn expire_page_number_prefix(&self, hwnd: HWND) {
        let expired = self.page_number_prefix.borrow().as_ref().is_some_and(|prefix| {
            prefix.action.is_none() && Instant::now() >= prefix.deadline
        });
        if expired && let Some(prefix) = self.page_number_prefix.take() {
            self.finish_page_number_prefix(hwnd, prefix);
        }
    }

    fn finish_page_number_prefix(&self, hwnd: HWND, prefix: PageNumberPrefix) {
        let _ = unsafe { KillTimer(Some(hwnd), PAGE_NUMBER_PREFIX_TIMER) };
        if prefix.action == Some(PrefixAction::IgnoreTable)
            || !self.page_number_prefix_ready(hwnd) || !self.drain_tsf(hwnd, false)
            || !self.page_number_prefix_target_is_current(hwnd, &prefix.target)
        {
            return;
        }
        match prefix.action {
            Some(PrefixAction::PageNumber) => self.change_page_number_placement(hwnd),
            Some(PrefixAction::InsertTable) => {
                if self.body_insert_prefix_target_ready() {
                    self.run_file_command(hwnd, FileCommand::InsertTable);
                }
            }
            Some(PrefixAction::InsertFootnote) => {
                if self.body_insert_prefix_target_ready() {
                    self.run_file_command(hwnd, FileCommand::AddFootnote);
                }
            }
            Some(PrefixAction::InsertEndnote) => {
                if self.body_insert_prefix_target_ready() {
                    self.run_file_command(hwnd, FileCommand::AddEndnote);
                }
            }
            Some(action @ (PrefixAction::InsertPicture | PrefixAction::InsertEquation)) => {
                if self.body_insert_prefix_target_ready() {
                    let command = if action == PrefixAction::InsertPicture {
                        FileCommand::InsertPng
                    } else {
                        FileCommand::InsertEquation
                    };
                    self.run_file_command(hwnd, command);
                }
            }
            None => self.run_file_command(hwnd, FileCommand::New),
            Some(PrefixAction::IgnoreTable) => (),
        }
    }

    pub(super) fn change_page_number_placement(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().current_page_number_placement();
        // Hangul's 쪽 번호 매기기 dialog opens in any document; a document the editor cannot
        // number is reported after 넣기.
        // A document the reviewed path refuses (unsaved, long, several sections) is read loosely.
        let loose = if captured.is_err() { self.preview.borrow().section_page_number_anywhere().ok().flatten() } else { None };
        let current = captured.as_ref().ok().and_then(|captured| captured.2.map(|placement| placement.location)).or_else(|| {
            loose.and_then(|(code, _, _)| jueony_editor_native::PageNumberLocation::ALL.into_iter().find(|place| *place as u8 == code))
        });
        let style = self.preview.borrow().section_page_number_style().ok().flatten().or(loose.map(|(_, shape, dashes)| (shape, dashes)));
        crate::page_number_dialog::offer_style(style);
        self.file_prompt.set(true);
        let chosen = crate::page_number_dialog::choose_page_number_location(hwnd, current);
        self.file_prompt.set(false);
        let wanted_style = crate::page_number_dialog::take_style();
        let (none, start) = crate::page_number_dialog::take_extra();
        let Some(position) = chosen else { return };
        if none {
            // 쪽 번호 없음 takes the number away, whichever path placed it.
            let Some(scope) = self.capture_formatting_target(hwnd) else { return };
            if self.tsf_is_composing() { return; }
            return self.run_formatting_edit(hwnd, scope, |preview| {
                if preview.set_section_page_number_anywhere(0, 0, true).is_err() {
                    preview.show_notice("현재 문서에서 쪽 번호를 안전하게 지울 수 없습니다.");
                }
            });
        }
        // A 시작 번호 goes in first: a paragraph that already holds the number takes no 새 번호.
        // 가,나,다 and 一,二,三 are shapes only the general path lays out.
        let captured = if start > 1 || wanted_style.is_some_and(|(shape, _)| shape > 5) { Err(jueony_editor_native::DocumentError::Unsupported) } else { captured };
        let Ok(captured) = captured else {
            let (shape, dashes) = wanted_style.unwrap_or((0, true));
            let Some(scope) = self.capture_formatting_target(hwnd) else { return };
            if self.tsf_is_composing() { return; }
            return self.run_formatting_edit(hwnd, scope, |preview| {
                let restarted = start <= 1 || preview.insert_new_number(0, start).is_ok();
                if preview.set_section_page_number_anywhere(position as u8, shape, dashes).is_err() {
                    preview.show_notice("현재 문서에 쪽 번호를 안전하게 넣을 수 없습니다.");
                } else if !restarted {
                    preview.show_notice("쪽 번호는 넣었지만 시작 번호는 적용할 수 없습니다.");
                }
            });
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        if self.tsf_is_composing() { return; }
        self.run_formatting_edit(hwnd, scope, |preview| {
            if let Err(_error) = preview.apply_page_number_placement(captured, position) {
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                if captured.2.is_none() && preview.preferred_format() == jueony_editor_native::DocumentFormat::Hwpx {
                    eprintln!("First HWPX page number application returned {_error:?}.");
                }
                preview.show_notice("현재 문서에 쪽 번호 위치를 안전하게 적용할 수 없습니다.");
            } else if let Some(wanted) = wanted_style {
                // 번호 모양 and 줄표 넣기 go onto the number once it is in place.
                // Where the reviewed path refuses the shape (an HWP document), the general one sets it (12-25).
                if Some(wanted) != style.or(Some((0, true))) && preview.set_section_page_number_style(Some(wanted)).is_err()
                    && preview.set_section_page_number_anywhere(position as u8, wanted.0, wanted.1).is_err()
                {
                    preview.show_notice("쪽 번호는 넣었지만 이 번호 모양은 적용할 수 없습니다.");
                }
            }
        });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
    use crate::window::{MenuCommand, Window, window_tabs_test::{drive_single_line_dialog, on_test_desktop}};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};
    use std::{cell::RefCell, path::{Path, PathBuf}};
    use windows::Win32::Foundation::{HANDLE, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWLP_USERDATA, GetWindowLongPtrW, SW_SHOWNOACTIVATE, SendMessageW, ShowWindow, WM_COMMAND,
    };

    const TITLE: &str = "쪽 번호 위치";
    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const BODY_TEXT: &str = "쪽 번호와 별도인 원문";

    thread_local! {
        static CHANGE: RefCell<Option<(&'static str, PathBuf)>> = const { RefCell::new(None) };
        static CARET_AFTER_CAPTURE: std::cell::Cell<Option<jueony_editor_native::TextPosition>> =
            const { std::cell::Cell::new(None) };
    }

    fn command(hwnd: HWND, command: MenuCommand) {
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
    }

    fn set_protection(workspace_path: &Path, protected: bool) {
        let store = WorkspaceStore::open(workspace_path).unwrap();
        let id = store.state().active_workspace().unwrap();
        let root = store.state().workspace(id).unwrap().work_root().unwrap();
        WorkspaceMutations::for_workspace(root, workspace_path, id).unwrap()
            .protect_directory(&FolderRelativePath::root(), protected).unwrap();
    }

    fn change_during_dialog(hwnd: HWND) {
        let (case, path) = CHANGE.take().unwrap();
        let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) };
        assert!(state.file_prompt.get());
        match case {
            "file" => {
                let previous = path.with_extension("displaced");
                std::fs::rename(&path, &previous).unwrap();
                std::fs::copy(previous, path).unwrap();
            }
            "tab" => assert!(state.create_document_tab(hwnd, None)),
            "workspace" => {
                let mut store = WorkspaceStore::open(&path).unwrap();
                let id = store.state().active_workspace().unwrap();
                let name = format!("변경한 합성 업무 {}", store.state().revision());
                store.apply(WorkspaceCommand::RenameWorkspace { workspace: id, name: &name }).unwrap();
            }
            "protect" => set_protection(&path, true),
            "ime" => {
                assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
                assert!(state.tsf_is_composing());
            }
            _ => unreachable!(),
        }
    }

    pub(super) fn fixture(format: DocumentFormat, numbered: bool) -> Vec<u8> {
        if format == DocumentFormat::Hwpx && numbered {
            return include_bytes!("../tests/fixtures/n021-numbered.hwpx").to_vec();
        }
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        seed.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: BODY_TEXT }).unwrap();
        if numbered {
            let mut hwp = rhwp_wrap::open_document(&seed.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            assert!(hwp.set_page_number_placement(FIRST, None, rhwp_wrap::PageNumberLocation::TopCenter).unwrap());
            return hwp.encode(format).unwrap();
        }
        seed.encode(format).unwrap()
    }

    pub(super) fn hwpx_settings(bytes: &[u8]) -> String {
        use std::io::{Cursor, Read};
        let mut package = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut settings = String::new();
        package.by_name("settings.xml").unwrap().read_to_string(&mut settings).unwrap();
        settings
    }

    fn later_hwpx_caret_fixture(position: u32, hwp5_origin: bool) -> Vec<u8> {
        use std::io::{Cursor, Write};
        use jueony_editor_native::{Paragraph, TextPosition};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let body = format!("{BODY_TEXT}\n본문😀 뒤");
        let version = editor.paste_body(blank, start, start, &body).unwrap().version;
        let bytes = editor.encode_document(version, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        let mut settings = hwpx_settings(&bytes);
        let xml = roxmltree::Document::parse(&settings).unwrap();
        let caret_tag = xml.root_element().children().find(|node| node.has_tag_name("CaretPosition")).unwrap().range();
        settings.replace_range(caret_tag, &format!("<ha:CaretPosition listIDRef=\"0\" paraIDRef=\"1\" pos=\"{position}\"/>"));

        let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(input.by_name("META-INF/rhwp-hwp5-origin").is_ok());
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let entry = input.by_index(index).unwrap();
            if !hwp5_origin && entry.name() == "META-INF/rhwp-hwp5-origin" { continue; }
            if entry.name() == "settings.xml" {
                output.start_file(entry.name(), SimpleFileOptions::default()).unwrap();
                output.write_all(settings.as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        output.finish().unwrap().into_inner()
    }

    fn move_body_caret_before_page_number_confirmation(hwnd: HWND) {
        let Some(state) = (unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() })
            .filter(|state| state.file_prompt.get()) else { return };
        if let Some(caret) = CARET_AFTER_CAPTURE.take() {
            state.preview.borrow_mut().return_from_story(caret);
        }
    }

    #[test]
    fn n021_page_number_approval_rejects_late_body_caret_in_both_formats() {
        use jueony_editor_native::{Paragraph, TextPosition};

        crate::window::window_tabs_test::on_worker_desktop(
            "n021_page_number_approval_rejects_late_body_caret_in_both_formats",
            || {
                let scratch = tempfile::tempdir().unwrap();
                let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
                let window = Window::create().unwrap();
                let (state, hwnd) = (&window.state, window.hwnd);
                state.load_view_profile(profile);
                state.enable_document_tabs(hwnd).unwrap();
                unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
                let menu = MenuCommand::PageNumberPlacement;
                let paragraph = Paragraph { section: 0, index: 0 };
                let initial = TextPosition { paragraph, byte: 0 };
                let moved = TextPosition { paragraph, byte: BODY_TEXT.len() };
                for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                    let original = fixture(format, true);
                    let path = scratch.path().join(format!("numbered.{ext}"));
                    std::fs::write(&path, &original).unwrap();
                    assert!(state.create_document_tab(hwnd, Some(path.clone())));
                    state.preview.borrow_mut().return_from_story(initial);
                    let placement = || state.preview.borrow().current_page_number_placement().unwrap();
                    let before = placement();
                    let tab = state.active_document_tab().unwrap();
                    assert_eq!(before.1, initial);
                    assert_eq!(before.2.unwrap().location, TopCenter);

                    CARET_AFTER_CAPTURE.set(Some(moved));
                    drive_single_line_dialog(&window, menu, TITLE, Some("2"),
                        Some(move_body_caret_before_page_number_confirmation));
                    assert!(CARET_AFTER_CAPTURE.take().is_none(), "{ext}: modal callback did not run");
                    assert_eq!(state.active_document_tab(), Some(tab));
                    assert_eq!(placement(), (before.0, moved, before.2));
                    assert_eq!(state.preview.borrow().notice(), Some("서식을 열었을 때의 대상이 변경되었습니다."));
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(placement(), (before.0, moved, before.2));
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    assert_eq!(std::fs::read(&path).unwrap(), original);

                    drive_single_line_dialog(&window, menu, TITLE, Some("2"), None);
                    let after = placement();
                    assert_eq!(after.0.revision, before.0.revision + 1);
                    assert_eq!(after.2.unwrap().location, BottomCenter);
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(placement().2, before.2);
                    assert_eq!(std::fs::read(path).unwrap(), original);
                    eprintln!("{ext}: late caret rejected without Undo, fresh approval accepted");
                }
            },
        );
    }

    #[test]
    fn n021_menu_revalidates_and_saves_hwp_and_hwpx() {
        on_test_desktop("N021PageNumber", |desktop| {
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
            let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let root = scratch.path().join("work");
            std::fs::create_dir(&root).unwrap();
            let mut store = WorkspaceStore::open(&workspace_path).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            store.set_work_root(store.state().active_workspace().unwrap(), Some(&root)).unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            state.load_view_profile(profile);
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            let menu = MenuCommand::PageNumberPlacement;
            assert_eq!(menu as usize, 1822);

            for (format, ext, numbered) in [
                (DocumentFormat::Hwp, "hwp", false), (DocumentFormat::Hwp, "hwp", true),
                (DocumentFormat::Hwpx, "hwpx", true),
            ] {
                let original = fixture(format, numbered);
                for case in ["cancel", "date-input", "file", "tab", "workspace", "protect", "apply"] {
                    let path = root.join(format!("{numbered}-{case}.{ext}"));
                    std::fs::write(&path, &original).unwrap();
                    assert!(state.create_document_tab(hwnd, Some(path.clone())));
                    let before = state.preview.borrow().current_page_number_placement().unwrap();
                    assert_eq!(before.2.map(|placement| placement.location), numbered.then_some(TopCenter));
                    let callback = if matches!(case, "file" | "tab" | "workspace" | "protect") {
                        CHANGE.replace(Some((case, if matches!(case, "workspace" | "protect") {
                            workspace_path.clone()
                        } else { path.clone() })));
                        Some(change_during_dialog as fn(HWND))
                    } else { None };
                    let input = match case {
                        "cancel" => None,
                        "date-input" => Some("2026-11-26"),
                        _ => Some("2"),
                    };
                    drive_single_line_dialog(&window, menu, TITLE, input, callback);
                    assert!(CHANGE.take().is_none());
                    if case == "tab" { state.cycle_document_tab(hwnd, true); }
                    if case == "protect" { set_protection(&workspace_path, false); }
                    if case != "apply" {
                        assert_eq!(state.preview.borrow().current_page_number_placement().unwrap(), before);
                        command(hwnd, MenuCommand::Undo);
                        assert_eq!(state.preview.borrow().current_page_number_placement().unwrap(), before);
                    } else {
                        let preview = state.preview.borrow();
                        let after = preview.current_page_number_placement().unwrap();
                        assert_eq!(after.0.revision, before.0.revision + 1);
                        assert_eq!(after.2.unwrap().location, BottomCenter);
                        assert!(preview.page().unwrap().text.iter().any(|run| run.text == "- 1 -"));
                        drop(preview);
                        for (label, location) in [
                            ("applied", Some(BottomCenter)), ("undo", numbered.then_some(TopCenter)), ("redo", Some(BottomCenter)),
                        ] {
                            if label == "undo" { command(hwnd, MenuCommand::Undo); }
                            if label == "redo" { command(hwnd, MenuCommand::Redo); }
                            let output = scratch.path().join(format!("{numbered}-{label}.{ext}"));
                            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let mut reopened = jueony_editor_native::open();
                            let version = reopened.open_file(output).unwrap();
                            assert_eq!(reopened.page_number_placement(version).unwrap().map(|placement| placement.location), location);
                            assert_eq!(reopened.paragraph(version, jueony_editor_native::Paragraph { section: 0, index: 0 }).unwrap(),
                                "쪽 번호와 별도인 원문");
                            let layout = reopened.page_layout(version, 0..1).unwrap();
                            let page = &layout.pages[0];
                            let number = page.text.iter().find(|run| run.text == "- 1 -");
                            match location {
                                None => assert!(number.is_none()),
                                Some(TopCenter) => assert!(number.unwrap().bounds.y < page.size.height / 4.0),
                                Some(BottomCenter) => assert!(number.unwrap().bounds.y > page.size.height * 0.75),
                                // This flow only places the number top or bottom centre.
                                Some(other) => unreachable!("{other:?}"),
                            }
                        }
                    }
                    assert_eq!(std::fs::read(path).unwrap(), original);
                }
            }

            let path = root.join("first.hwpx");
            std::fs::write(&path, fixture(DocumentFormat::Hwpx, false)).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path)));
            let before = state.preview.borrow().document_version();
            command(hwnd, menu);
            assert_eq!(state.preview.borrow().document_version(), before);
            assert!(state.preview.borrow().current_page_number_placement().is_err());

            let later = jueony_editor_native::Paragraph { section: 0, index: 1 };
            let target = jueony_editor_native::TextPosition { paragraph: later, byte: "본문😀".len() };
            for (label, position, hwp5_origin) in [("invalid-caret", 3, true), ("unmarked-caret", 4, false)] {
                let path = root.join(format!("{label}.hwpx"));
                let unsupported = later_hwpx_caret_fixture(position, hwp5_origin);
                std::fs::write(&path, &unsupported).unwrap();
                assert!(state.create_document_tab(hwnd, Some(path.clone())));
                state.preview.borrow_mut().return_from_story(target);
                let before = state.preview.borrow().document_version();
                assert!(state.preview.borrow().current_page_number_placement().is_err(), "{label}");
                command(hwnd, menu);
                assert_eq!(state.preview.borrow().document_version(), before, "{label}");
                assert_eq!(std::fs::read(path).unwrap(), unsupported, "{label}");
            }

            let path = root.join("later-first.hwpx");
            let original = later_hwpx_caret_fixture(4, true);
            let original_settings = hwpx_settings(&original);
            std::fs::write(&path, &original).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            state.preview.borrow_mut().return_from_story(target);
            let before = state.preview.borrow().current_page_number_placement().unwrap();
            assert_eq!(before.1, target);
            assert_eq!(before.2, None);
            let initial_page = state.preview.borrow().page().unwrap().clone();
            drive_single_line_dialog(&window, menu, TITLE, Some("2"), None);
            let applied = state.preview.borrow().current_page_number_placement().unwrap();
            let expected = Some(jueony_editor_native::PageNumberPlacement { owner: later, location: BottomCenter });
            assert_eq!(applied.0.revision, before.0.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!((applied.1, applied.2), (target, expected));
            for (label, placement) in [("first", expected), ("undo", None), ("redo", expected)] {
                if label == "undo" { command(hwnd, MenuCommand::Undo); }
                if label == "redo" { command(hwnd, MenuCommand::Redo); }
                let output = scratch.path().join(format!("later-{label}.hwpx"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let bytes = std::fs::read(output).unwrap();
                assert_eq!(hwpx_settings(&bytes), original_settings, "{label}: exact persisted HWPX caret");
                let mut reopened = jueony_editor_native::open();
                let version = reopened.open_document(&bytes).unwrap();
                assert_eq!(reopened.page_number_placement(version).unwrap(), placement);
                let mut layout = reopened.page_layout(version, 0..1).unwrap();
                assert_eq!(layout.total_pages, 1);
                let page = &mut layout.pages[0];
                let number = page.text.iter().position(|run| run.text == "- 1 -");
                assert_eq!(number.is_some(), placement.is_some());
                if let Some(index) = number {
                    assert!(page.text.remove(index).bounds.y > page.size.height * 0.75);
                }
                assert_eq!(*page, initial_page);
            }
            assert_eq!(std::fs::read(path).unwrap(), original);

            let path = root.join("composition.hwp");
            std::fs::write(&path, fixture(DocumentFormat::Hwp, false)).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path)));
            state.attach_tsf(hwnd);
            let before = state.preview.borrow().document_version();
            assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
            assert!(state.tsf_is_composing());
            command(hwnd, menu);
            assert_eq!(state.preview.borrow().document_version(), before);
            let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
            CHANGE.replace(Some(("ime", PathBuf::new())));
            drive_single_line_dialog(&window, menu, TITLE, Some("1"), Some(change_during_dialog));
            assert!(CHANGE.take().is_none());
            assert_eq!(state.preview.borrow().document_version(), before);
            let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
            MACRO_TEST_PROFILE.take();
        });
    }
}
