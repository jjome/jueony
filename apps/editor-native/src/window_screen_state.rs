//! Keeps the editor window's frame and the left workspace pane between runs
//! (N017). Both live in the Windows profile, so every window of the profile
//! starts from the last closed window. A frame that no longer lies on any
//! monitor is ignored and the startup fit applies.

use std::mem::size_of;

use super::{HWND, WindowState, dpi};
use jueony_editor_native::screen_state::{ScreenStateStore, WindowPlacementState};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect},
    UI::WindowsAndMessaging::{GetWindowPlacement, IsZoomed, SetWindowPlacement, WINDOWPLACEMENT},
};

impl WindowState {
    fn screen_state_store(&self, create: bool) -> Option<ScreenStateStore> {
        let profile = self.view_profile.try_borrow().ok()?.clone()?;
        let directory = if create { profile.ensure().ok()? } else { profile.existing().ok().flatten()? };
        crate::preference_session::screen_state_at(&directory).ok()
    }

    /// Records the normal frame and maximized state when the window closes.
    pub(super) fn persist_window_placement(&self, hwnd: HWND) {
        let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if unsafe { GetWindowPlacement(hwnd, &mut placement) }.is_err() {
            return;
        }
        let frame = placement.rcNormalPosition;
        let state = WindowPlacementState {
            left: frame.left, top: frame.top, right: frame.right, bottom: frame.bottom,
            maximized: unsafe { IsZoomed(hwnd) }.as_bool(), dpi: dpi(hwnd),
        };
        if !state.is_valid() {
            return;
        }
        if let Some(store) = self.screen_state_store(true) {
            let _ = store.save_window_placement(state);
        }
    }

    /// Applies the recorded frame to the hidden startup window. Returns
    /// whether the window should be shown maximized.
    pub(super) fn restore_window_placement(&self, hwnd: HWND) -> bool {
        let Some(store) = self.screen_state_store(false) else { return false };
        let Ok(Some(saved)) = store.load_window_placement() else { return false };
        let frame = RECT { left: saved.left, top: saved.top, right: saved.right, bottom: saved.bottom };
        if unsafe { MonitorFromRect(&frame, MONITOR_DEFAULTTONULL) }.is_invalid() {
            return false;
        }
        // The zero show command keeps the window hidden until startup shows it.
        let placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32, rcNormalPosition: frame, ..Default::default()
        };
        if unsafe { SetWindowPlacement(hwnd, &placement) }.is_err() {
            return false;
        }
        saved.maximized
    }

    pub(super) fn save_workspace_pane_view(&self) {
        let shown = self.workspace_pane_shown();
        if let Some(store) = self.screen_state_store(true) {
            let _ = store.save_workspace_pane(shown);
        }
    }

    /// Opens the workspace pane at startup when it was last shown.
    pub(super) fn restore_workspace_pane(&self, hwnd: HWND) {
        let Some(store) = self.screen_state_store(false) else { return };
        if matches!(store.load_workspace_pane(), Ok(Some(true))) && !self.workspace_pane_shown() {
            self.toggle_workspace_pane(hwnd);
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod win32_tests {
    use super::*;
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use crate::window::{Window, window_tabs_test::on_worker_desktop};
    use std::path::PathBuf;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindow, SW_MAXIMIZE, SW_SHOW, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos,
        ShowWindow, WM_CLOSE,
    };

    const ROOT: &str = "JUEONY_N017_SCREEN_STATE_ROOT";
    const PROBE: &str = "window::window_screen_state::win32_tests::n017_screen_state_restart_probe";

    fn normal_frame(hwnd: HWND) -> RECT {
        let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe { GetWindowPlacement(hwnd, &mut placement) }.unwrap();
        placement.rcNormalPosition
    }

    fn sides(frame: RECT) -> (i32, i32, i32, i32) {
        (frame.left, frame.top, frame.right, frame.bottom)
    }

    /// The normal frame, the maximized state and the workspace pane recorded
    /// when the window closes come back in a new process, and the record is
    /// not rewritten by reading it.
    #[test]
    fn n017_window_frame_maximized_state_and_workspace_pane_return_in_a_new_process() {
        on_worker_desktop("n017_window_frame_maximized_state_and_workspace_pane_return_in_a_new_process", || {
            let root = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile.clone());
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                SetWindowPos(hwnd, None, 60, 50, 900, 700, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
            }
            let frame = normal_frame(hwnd);
            assert!(!state.workspace_pane_shown());
            state.toggle_workspace_pane(hwnd);
            assert!(state.workspace_pane_shown());
            unsafe { let _ = ShowWindow(hwnd, SW_MAXIMIZE); }
            assert!(unsafe { IsZoomed(hwnd) }.as_bool());
            assert_eq!(sides(normal_frame(hwnd)), sides(frame), "maximizing keeps the normal frame");
            unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
            assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
            drop(window);

            let store = ScreenStateStore::open(&profile.existing().unwrap().unwrap()).unwrap();
            let saved = store.load_window_placement().unwrap().unwrap();
            assert_eq!((saved.left, saved.top, saved.right, saved.bottom), sides(frame));
            assert!(saved.maximized);
            assert_eq!(store.load_workspace_pane().unwrap(), Some(true));

            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", PROBE, "--nocapture"]).env(ROOT, root.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("restored the frame, the maximized state and the workspace pane"), "{stdout} {stderr}");
            assert_eq!(store.load_window_placement().unwrap(), Some(saved));
            assert_eq!(store.load_workspace_pane().unwrap(), Some(true));
        });
    }

    #[test]
    fn n017_screen_state_restart_probe() {
        if std::env::var_os(ROOT).is_none() { return }
        // The worker desktop takes a plain function, so the closure reads the root itself.
        on_worker_desktop(PROBE, || {
            let root = std::env::var_os(ROOT).unwrap();
            let profile = ProfileDirectory::from_local_app_data(&PathBuf::from(&root), ProfileArea::ViewPreferences).unwrap();
            let saved = ScreenStateStore::open(&profile.existing().unwrap().unwrap()).unwrap()
                .load_window_placement().unwrap().unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile);
            // The startup path applies the frame to the hidden window, then shows it.
            assert!(state.restore_window_placement(hwnd), "the window comes back maximized");
            assert_eq!(sides(normal_frame(hwnd)), (saved.left, saved.top, saved.right, saved.bottom));
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWMAXIMIZED); }
            assert!(!state.workspace_pane_shown());
            state.restore_workspace_pane(hwnd);
            assert!(state.workspace_pane_shown());
            eprintln!("restored the frame, the maximized state and the workspace pane");
            unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
            assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        });
    }
}
