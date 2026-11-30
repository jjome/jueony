use std::path::Path;
use windows::{
    core::{PCWSTR, w},
    Win32::{
        Foundation::{HWND, POINT},
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_GRAYED, MF_STRING,
            TPM_NONOTIFY, TPM_RETURNCMD, TPM_WORKAREA, TrackPopupMenu,
        },
    },
};

struct Popup(HMENU);

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe { let _ = DestroyMenu(self.0); }
    }
}

pub(super) enum Action { Protect(bool), Rename, CreateFolder, ImportCopy, Move, Duplicate, OpenNewTab, CopyToFolder }

fn build(directly_locked: bool, ancestor: Option<&Path>, document: bool, show_protection: bool) -> windows::core::Result<Popup> {
    let popup = Popup(unsafe { CreatePopupMenu()? });
    if let Some(path) = ancestor {
        let text = format!("상위 폴더 수정 금지: {}", path.display()).replace('&', "&&");
        let text: Vec<_> = text.encode_utf16().chain([0]).collect();
        unsafe { AppendMenuW(popup.0, MF_STRING | MF_GRAYED, 0, PCWSTR(text.as_ptr()))? };
    }
    let (id, label) = if directly_locked { (2, w!("수정 금지 해제")) } else { (1, w!("수정 금지")) };
    if show_protection { unsafe { AppendMenuW(popup.0, MF_STRING, id, label)? }; }
    let flags = if directly_locked || ancestor.is_some() { MF_STRING | MF_GRAYED } else { MF_STRING };
    let (id, label) = if document { (3, w!("이름 변경")) } else { (4, w!("새 폴더")) };
    unsafe { AppendMenuW(popup.0, flags, id, label)? };
    if document {
        unsafe { AppendMenuW(popup.0, flags, 6, w!("폴더로 이동…"))? };
        if !directly_locked && ancestor.is_none() {
            unsafe {
                AppendMenuW(popup.0, MF_STRING, 7, w!("저장본 사본 만들기…"))?;
                AppendMenuW(popup.0, MF_STRING, 9, w!("저장본을 다른 작업 폴더에 복사…"))?;
            }
        }
        unsafe { AppendMenuW(popup.0, MF_STRING, 8, w!("새 탭에서 열기"))? };
    } else {
        unsafe { AppendMenuW(popup.0, flags, 5, w!("문서 사본 반입…"))? };
    }
    Ok(popup)
}

pub(super) fn show(
    owner: HWND, point: POINT, directly_locked: bool, ancestor: Option<&Path>, document: bool, show_protection: bool,
) -> windows::core::Result<Option<Action>> {
    let popup = build(directly_locked, ancestor, document, show_protection)?;
    let result = unsafe {
        TrackPopupMenu(popup.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_WORKAREA, point.x, point.y, None, owner, None)
    };
    Ok(match result.0 { 1 => Some(Action::Protect(true)), 2 => Some(Action::Protect(false)), 3 => Some(Action::Rename), 4 => Some(Action::CreateFolder), 5 => Some(Action::ImportCopy), 6 => Some(Action::Move), 7 => Some(Action::Duplicate), 8 => Some(Action::OpenNewTab), 9 => Some(Action::CopyToFolder), _ => None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuItemID, GetMenuState, GetMenuStringW, MF_BYPOSITION,
    };

    #[test]
    fn native_popup_displays_inherited_folder_and_only_the_direct_action() {
        let plain = build(false, None, false, true).unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(plain.0)) }, 3);
        assert_eq!(unsafe { GetMenuItemID(plain.0, 0) }, 1);
        assert_eq!(unsafe { GetMenuItemID(plain.0, 1) }, 4);
        assert_eq!(unsafe { GetMenuItemID(plain.0, 2) }, 5);
        let locked = build(true, None, false, true).unwrap();
        assert_ne!(unsafe { GetMenuState(locked.0, 2, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        assert_ne!(unsafe { GetMenuState(locked.0, 1, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        let inherited = build(true, Some(Path::new(r"C:\합성 & 보호")), true, true).unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(inherited.0)) }, 5);
        assert_eq!(unsafe { GetMenuItemID(inherited.0, 4) }, 8);
        assert_eq!(unsafe { GetMenuState(inherited.0, 4, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        assert_eq!(unsafe { GetMenuItemID(inherited.0, 1) }, 2);
        assert_eq!(unsafe { GetMenuItemID(inherited.0, 2) }, 3);
        assert_ne!(unsafe { GetMenuState(inherited.0, 2, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        assert_eq!(unsafe { GetMenuItemID(inherited.0, 3) }, 6);
        assert_ne!(unsafe { GetMenuState(inherited.0, 3, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        let writable = build(false, None, true, true).unwrap();
        assert_eq!(unsafe { GetMenuItemID(writable.0, 1) }, 3);
        assert_eq!(unsafe { GetMenuState(writable.0, 1, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        assert_eq!(unsafe { GetMenuState(writable.0, 2, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        assert_eq!(unsafe { GetMenuItemID(writable.0, 4) }, 9);
        assert_eq!(unsafe { GetMenuState(writable.0, 4, MF_BYPOSITION) } & MF_GRAYED.0, 0);
        let state = unsafe { GetMenuState(inherited.0, 0, MF_BYPOSITION) };
        assert_ne!(state & MF_GRAYED.0, 0);
        let mut text = [0; 128];
        let count = unsafe { GetMenuStringW(inherited.0, 0, Some(&mut text), MF_BYPOSITION) };
        assert!(count > 0);
        assert!(String::from_utf16_lossy(&text[..count as usize]).contains(r"C:\합성 && 보호"));
    }
}
