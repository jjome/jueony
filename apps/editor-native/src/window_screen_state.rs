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
