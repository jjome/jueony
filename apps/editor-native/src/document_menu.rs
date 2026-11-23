use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, DestroyMenu, HMENU, MF_POPUP, MF_STRING, SetMenu,
    },
};
use windows::core::{PCWSTR, Result, w};

#[repr(u16)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MenuCommand {
    New = 1000,
    Open,
    Save,
    SaveAs,
    ExportPdf,
    Print,
    Recover,
    Close,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Bold,
    Italic,
    Underline,
    Find,
    Replace,
    PreviousPage,
    NextPage,
    FitPage,
    ActualSize,
    Workspaces,
    ModelPrompt,
    ModelOpenAi,
    ModelClaude,
    ModelGemini,
    ModelHyperClova,
    ModelRewrite,
    PageSetup,
    InsertPng,
    ModelWithReference,
}

type MenuItems = &'static [(MenuCommand, PCWSTR)];

const MENUS: &[(PCWSTR, MenuItems)] = &[
    (w!("파일(&F)"), &[
        (MenuCommand::New, w!("새 문서\tCtrl+N")),
        (MenuCommand::Open, w!("열기\tCtrl+O")),
        (MenuCommand::Save, w!("저장\tCtrl+S")),
        (MenuCommand::SaveAs, w!("새 이름으로 저장\tCtrl+Shift+S")),
        (MenuCommand::PageSetup, w!("용지 설정")),
        (MenuCommand::ExportPdf, w!("PDF 내보내기\tCtrl+Shift+E")),
        (MenuCommand::Print, w!("인쇄\tCtrl+P")),
        (MenuCommand::Recover, w!("자동 복구본 관리")),
        (MenuCommand::Close, w!("창 닫기")),
    ]),
    (w!("편집(&E)"), &[
        (MenuCommand::Undo, w!("실행 취소\tCtrl+Z")),
        (MenuCommand::Redo, w!("다시 실행\tCtrl+Y")),
        (MenuCommand::Cut, w!("잘라내기\tCtrl+X")),
        (MenuCommand::Copy, w!("복사\tCtrl+C")),
        (MenuCommand::Paste, w!("붙여넣기\tCtrl+V")),
        (MenuCommand::Bold, w!("굵게\tCtrl+B")),
        (MenuCommand::Italic, w!("기울임\tCtrl+I")),
        (MenuCommand::Underline, w!("밑줄\tCtrl+U")),
        (MenuCommand::Find, w!("본문 찾기\tCtrl+F")),
        (MenuCommand::Replace, w!("본문 바꾸기\tCtrl+H")),
        (MenuCommand::InsertPng, w!("PNG 그림 넣기")),
    ]),
    (w!("보기(&V)"), &[
        (MenuCommand::PreviousPage, w!("이전 쪽\tCtrl+PageUp")),
        (MenuCommand::NextPage, w!("다음 쪽\tCtrl+PageDown")),
        (MenuCommand::FitPage, w!("쪽 맞춤")),
        (MenuCommand::ActualSize, w!("실제 크기")),
    ]),
    (w!("업무(&W)"), &[
        (MenuCommand::Workspaces, w!("업무와 채팅 관리\tCtrl+Shift+W")),
    ]),
    (w!("AI(&A)"), &[
        (MenuCommand::ModelPrompt, w!("AI 요청 열기\tCtrl+Shift+M")),
        (MenuCommand::ModelOpenAi, w!("OpenAI 요청")),
        (MenuCommand::ModelClaude, w!("Claude 요청")),
        (MenuCommand::ModelGemini, w!("Gemini 요청")),
        (MenuCommand::ModelHyperClova, w!("HyperCLOVA X 요청")),
        (MenuCommand::ModelRewrite, w!("선택 본문 수정 제안\tCtrl+Shift+R")),
        (MenuCommand::ModelWithReference, w!("참고 자료와 AI 요청")),
    ]),
];

impl MenuCommand {
    pub(crate) fn from_window_message(wparam: WPARAM, lparam: LPARAM) -> Option<Self> {
        if lparam.0 != 0 || wparam.0 > usize::from(u16::MAX) {
            return None;
        }
        MENUS.iter().flat_map(|(_, items)| items.iter()).find_map(|(command, _)| {
            (*command as usize == wparam.0).then_some(*command)
        })
    }
}

struct OwnedMenu(HMENU);

impl Drop for OwnedMenu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn create_menu_bar() -> Result<OwnedMenu> {
    let menu = OwnedMenu(unsafe { CreateMenu()? });
    for (heading, commands) in MENUS {
        let popup = OwnedMenu(unsafe { CreatePopupMenu()? });
        for (command, title) in *commands {
            unsafe { AppendMenuW(popup.0, MF_STRING, *command as usize, *title)? };
        }
        unsafe { AppendMenuW(menu.0, MF_POPUP, popup.0.0 as usize, *heading)? };
        std::mem::forget(popup);
    }
    Ok(menu)
}

pub(crate) fn install_document_menu(hwnd: HWND) -> Result<()> {
    let menu = create_menu_bar()?;
    // A successfully assigned menu is managed by its owner window.
    unsafe { SetMenu(hwnd, Some(menu.0))? };
    std::mem::forget(menu);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemID, GetSubMenu};

    #[test]
    fn win32_menu_ids_match_only_genuine_menu_commands() {
        let menu = create_menu_bar().unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(menu.0)) }, MENUS.len() as i32);
        let mut ids = HashSet::new();
        for (group, (_, items)) in MENUS.iter().enumerate() {
            let popup = unsafe { GetSubMenu(menu.0, group as i32) };
            assert_eq!(unsafe { GetMenuItemCount(Some(popup)) }, items.len() as i32);
            for (index, (command, _)) in items.iter().enumerate() {
                let id = unsafe { GetMenuItemID(popup, index as i32) } as usize;
                assert!(ids.insert(id));
                assert_eq!(MenuCommand::from_window_message(WPARAM(id), LPARAM(0)), Some(*command));
                assert!(MenuCommand::from_window_message(WPARAM(id), LPARAM(1)).is_none());
                assert!(MenuCommand::from_window_message(WPARAM(id | (1 << 16)), LPARAM(0)).is_none());
            }
        }
        assert!(MenuCommand::from_window_message(WPARAM(0), LPARAM(0)).is_none());
    }
}
