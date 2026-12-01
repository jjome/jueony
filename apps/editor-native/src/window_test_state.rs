//! Scoped overrides for the thread-local hooks that Win32 tests set.
//!
//! Each guard replaces one value and puts the previous value back when it is
//! dropped, including while a panic unwinds. `on_test_desktop` runs every
//! exercise on a fresh thread, so these values cannot reach another test.
//! The guards keep one test's later steps, and helpers that share its thread,
//! from seeing a value an earlier step left behind.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::thread::LocalKey;

use windows::Win32::Foundation::{HWND, POINT, RECT};

/// Restores one overridden value when dropped.
#[must_use = "the override ends when the guard is dropped"]
pub(crate) struct Restore(Option<Box<dyn FnOnce()>>);

impl Drop for Restore {
    fn drop(&mut self) {
        if let Some(restore) = self.0.take() {
            restore();
        }
    }
}

pub(crate) fn override_cell<T: 'static>(key: &'static LocalKey<Cell<T>>, value: T) -> Restore {
    let previous = key.replace(value);
    Restore(Some(Box::new(move || key.set(previous))))
}

pub(crate) fn override_ref_cell<T: 'static>(key: &'static LocalKey<RefCell<T>>, value: T) -> Restore {
    let previous = key.replace(value);
    Restore(Some(Box::new(move || drop(key.replace(previous)))))
}

/// The profile root that `ProfileDirectory::for_current_user` resolves to.
pub(crate) fn test_profile(root: Option<PathBuf>) -> Restore {
    override_ref_cell(&crate::profile_directory::MACRO_TEST_PROFILE, root)
}

/// The monitor work area that dialogs fit into.
pub(crate) fn test_work_area(area: Option<RECT>) -> Restore {
    override_cell(&crate::screen_fit::TEST_WORK_AREA, area)
}

/// The DPI reported for one test window.
pub(crate) fn test_window_dpi(dpi: Option<(HWND, u32)>) -> Restore {
    override_cell(&super::TEST_WINDOW_DPI, dpi)
}

/// The answer the form save dialog hook gives.
pub(crate) fn form_save_request(answer: Option<(PathBuf, bool)>) -> Restore {
    override_cell(&crate::file_dialog::modal_test::FORM_SAVE_REQUEST, answer)
}

/// Where style and bullet menus open.
pub(crate) fn style_menu_anchor(point: Option<POINT>) -> Restore {
    let previous = super::window_body_style::replace_test_style_menu_position(point);
    Restore(Some(Box::new(move || {
        super::window_body_style::replace_test_style_menu_position(previous);
    })))
}
