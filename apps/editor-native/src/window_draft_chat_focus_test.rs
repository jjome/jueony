use super::*;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETSEL};
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

pub(super) struct RecoveryChatFocus {
    transcript: HWND,
    text: String,
    range: (u32, u32),
}

impl RecoveryChatFocus {
    pub(super) fn focus(window: &Window, profile: &ProfileDirectory) -> Self {
        let (state, hwnd) = (&window.state, window.hwnd);
        state.load_view_profile(profile.with_area(ProfileArea::ViewPreferences));
        unsafe {
            SetWindowPos(hwnd, None, 0, 0, 1100 * dpi(hwnd) as i32 / 96, 740,
                SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        command(hwnd, MenuCommand::WorkspaceChatPane);
        window.draw_initial_frame().unwrap();
        let transcript = state.chat_pane.transcript_window().unwrap_or_else(|| {
            panic!("native chat transcript: {:?}", state.preview.borrow().notice());
        });
        unsafe {
            let _ = SetFocus(Some(transcript));
            SendMessageW(transcript, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(2)));
        }
        assert_eq!(unsafe { GetFocus() }, transcript);
        let (text, range) = read_transcript(transcript);
        assert!(text.contains("글상자 복구 업무"));
        assert_eq!(range, (0, 2));
        Self { transcript, text, range }
    }

    pub(super) fn assert_preserved_then_return_to_canvas(self, window: &Window, rectangle: BodyObjectAddress) {
        use crate::render::rectangle_story_probe::take_selected_box;

        let (state, hwnd) = (&window.state, window.hwnd);
        assert_eq!(state.chat_pane.transcript_window(), Some(self.transcript));
        assert_eq!(unsafe { GetFocus() }, self.transcript, "recovery must retain transcript focus");
        assert_eq!(read_transcript(self.transcript), (self.text, self.range));
        window.draw_initial_frame().unwrap();
        assert_eq!(take_selected_box(), None, "chat focus hides the canvas selection outline");
        assert!(state.rectangle_caret.get().is_none());

        unsafe { SendMessageW(self.transcript, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0.into())), Some(LPARAM(1))); }
        assert_eq!(unsafe { GetFocus() }, hwnd, "Escape from the transcript returns to the canvas");
        window.draw_initial_frame().unwrap();
        assert_eq!(take_selected_box(), Some(rectangle), "canvas focus shows the recovered Rectangle owner");
    }
}

fn read_transcript(transcript: HWND) -> (String, (u32, u32)) {
    let length = unsafe { GetWindowTextLengthW(transcript) } as usize;
    let mut buffer = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(transcript, &mut buffer) } as usize;
    let (mut start, mut end) = (0u32, 0u32);
    unsafe {
        SendMessageW(transcript, EM_GETSEL, Some(WPARAM((&raw mut start) as usize)), Some(LPARAM((&raw mut end) as isize)));
    }
    (String::from_utf16(&buffer[..read]).unwrap(), (start, end))
}
