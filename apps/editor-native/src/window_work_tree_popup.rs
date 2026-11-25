use std::path::Path;
use windows::{
    core::{PCWSTR, w},
    Win32::{
        Foundation::{HWND, POINT},
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_GRAYED, MF_STRING,
            TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu,
        },
    },
};

struct Popup(HMENU);

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe { let _ = DestroyMenu(self.0); }
    }
}

fn build(directly_locked: bool, ancestor: Option<&Path>) -> windows::core::Result<Popup> {
    let popup = Popup(unsafe { CreatePopupMenu()? });
    if let Some(path) = ancestor {
        let text = format!("상위 폴더 수정 금지: {}", path.display()).replace('&', "&&");
        let text: Vec<_> = text.encode_utf16().chain([0]).collect();
        unsafe { AppendMenuW(popup.0, MF_STRING | MF_GRAYED, 0, PCWSTR(text.as_ptr()))? };
    }
    let (id, label) = if directly_locked { (2, w!("수정 금지 해제")) } else { (1, w!("수정 금지")) };
    unsafe { AppendMenuW(popup.0, MF_STRING, id, label)? };
    Ok(popup)
}

pub(super) fn show(
    owner: HWND, point: POINT, directly_locked: bool, ancestor: Option<&Path>,
) -> windows::core::Result<Option<bool>> {
    let popup = build(directly_locked, ancestor)?;
    let result = unsafe { TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, owner, None) };
    Ok(match result.0 { 1 => Some(true), 2 => Some(false), _ => None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuItemID, GetMenuState, GetMenuStringW, MF_BYPOSITION,
    };

    #[test]
    fn native_popup_displays_inherited_folder_and_only_the_direct_action() {
        let plain = build(false, None).unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(plain.0)) }, 1);
        assert_eq!(unsafe { GetMenuItemID(plain.0, 0) }, 1);
        let inherited = build(true, Some(Path::new(r"C:\합성 & 보호"))).unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(inherited.0)) }, 2);
        assert_eq!(unsafe { GetMenuItemID(inherited.0, 1) }, 2);
        let state = unsafe { GetMenuState(inherited.0, 0, MF_BYPOSITION) };
        assert_ne!(state & MF_GRAYED.0, 0);
        let mut text = [0; 128];
        let count = unsafe { GetMenuStringW(inherited.0, 0, Some(&mut text), MF_BYPOSITION) };
        assert!(count > 0);
        assert!(String::from_utf16_lossy(&text[..count as usize]).contains(r"C:\합성 && 보호"));
    }
}
