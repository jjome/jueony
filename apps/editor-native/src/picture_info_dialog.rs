//! 그림 정보 (연결 정보): every picture of the document with its kind, page and path, and the
//! buttons that embed, link, replace or save the chosen ones.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;

use crate::hangul_dialog::{Control, Kind, Layout, c, off};
use crate::picture_form::{self as form, Form};

/// What the person asked for, with the rows chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PictureInfoAction {
    /// 그림 삽입: linked pictures go into the document.
    Embed(Vec<usize>),
    /// 삽입 그림 저장하기: the pictures are saved as files the document then links to.
    SaveAndLink(Vec<usize>),
    /// 그림 바꾸기: another file for one picture.
    Replace(usize),
    /// 경로 바꾸기: a new file for one linked picture.
    ChangePath(usize),
    /// 연결 그림 새로 고침.
    Refresh,
    /// 그림 목록 저장.
    SaveList,
    /// 이동: the page the picture is on.
    GoTo(usize),
}

/// One row: whether it is linked decides which buttons work.
pub(crate) struct PictureRow {
    pub(crate) text: String,
    pub(crate) linked: bool,
    pub(crate) path: String,
}

const LIST: u16 = 11420;
const EMBED: u16 = 11421;
const EMBED_ALL: u16 = 11422;
const SAVE: u16 = 11423;
const SAVE_ALL: u16 = 11424;
const REPLACE: u16 = 11425;
const PATH: u16 = 11426;
const REFRESH: u16 = 11427;
const SAVE_LIST: u16 = 11428;
const GO: u16 = 11429;
const SHOWN_PATH: u16 = 11430;

static LAYOUT: Layout = Layout { width: 620, height: 400, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 14] = [
    c(2, Kind::DefaultButton, [524, 11, 84, 28], "닫기"),
    c(0, Kind::Label, [16, 14, 480, 20], "그림 목록 (이름 · 종류 · 쪽 · 크기). 여러 그림을 눌러 함께 고를 수 있습니다."),
    c(LIST, Kind::MultiList, [16, 38, 480, 250], ""),
    c(SHOWN_PATH, Kind::Status, [16, 294, 480, 36], ""),
    c(EMBED, Kind::Button, [16, 336, 112, 26], "그림 삽입(&I)"),
    c(EMBED_ALL, Kind::Button, [134, 336, 112, 26], "모두 삽입(&A)"),
    c(SAVE, Kind::Button, [252, 336, 130, 26], "저장하고 연결(&S)..."),
    c(SAVE_ALL, Kind::Button, [388, 336, 140, 26], "모두 저장하고 연결..."),
    c(REPLACE, Kind::Button, [16, 366, 112, 26], "그림 바꾸기(&R)..."),
    c(PATH, Kind::Button, [134, 366, 112, 26], "경로 바꾸기(&P)..."),
    c(REFRESH, Kind::Button, [252, 366, 130, 26], "새로 고침(&F)"),
    c(SAVE_LIST, Kind::Button, [388, 366, 140, 26], "그림 목록 저장(&L)..."),
    c(GO, Kind::Button, [524, 60, 84, 28], "이동(&G)"),
    off(0, Kind::Label, [524, 100, 84, 20], ""),
];

/// Shows the list; `None` when it is closed.
pub(crate) fn show(owner: HWND, rows: &[PictureRow], chosen: Option<usize>) -> Option<PictureInfoAction> {
    let action: RefCell<Option<PictureInfoAction>> = RefCell::new(None);
    let refresh = |window: HWND| {
        let picked = form::list_rows(window, LIST, rows.len());
        let one = match picked.as_slice() { [one] => Some(*one), _ => None };
        form::enable(window, EMBED, picked.iter().any(|row| rows[*row].linked));
        form::enable(window, SAVE, picked.iter().any(|row| !rows[*row].linked));
        form::enable(window, REPLACE, one.is_some());
        form::enable(window, PATH, one.is_some_and(|row| rows[row].linked));
        form::enable(window, GO, one.is_some());
        form::set_text(window, SHOWN_PATH, one.map_or("", |row| rows[row].path.as_str()));
    };
    let open = |window: HWND| {
        let texts: Vec<String> = rows.iter().map(|row| row.text.clone()).collect();
        form::fill_list(window, LIST, &texts, None);
        if let Some(chosen) = chosen {
            form::choose_rows(window, LIST, &[chosen]);
        }
        form::enable(window, EMBED_ALL, rows.iter().any(|row| row.linked));
        form::enable(window, REFRESH, rows.iter().any(|row| row.linked));
        form::enable(window, SAVE_ALL, rows.iter().any(|row| !row.linked));
        form::enable(window, SAVE_LIST, !rows.is_empty());
        refresh(window);
    };
    let command = |window: HWND, id: u16, code: u16| {
        let picked = || form::list_rows(window, LIST, rows.len());
        let all = |linked: bool| rows.iter().enumerate().filter(|(_, row)| row.linked == linked).map(|(index, _)| index).collect::<Vec<_>>();
        let of_kind = |linked: bool| picked().into_iter().filter(|row| rows[*row].linked == linked).collect::<Vec<_>>();
        let asked = match (id, code) {
            (LIST, 1) => {
                refresh(window);
                return true;
            }
            (EMBED, 0) => PictureInfoAction::Embed(of_kind(true)),
            (EMBED_ALL, 0) => PictureInfoAction::Embed(all(true)),
            (SAVE, 0) => PictureInfoAction::SaveAndLink(of_kind(false)),
            (SAVE_ALL, 0) => PictureInfoAction::SaveAndLink(all(false)),
            (REPLACE | PATH | GO, 0) => {
                let Some(row) = picked().first().copied() else { return true };
                match id {
                    REPLACE => PictureInfoAction::Replace(row),
                    PATH => PictureInfoAction::ChangePath(row),
                    _ => PictureInfoAction::GoTo(row),
                }
            }
            (REFRESH, 0) => PictureInfoAction::Refresh,
            (SAVE_LIST, 0) => PictureInfoAction::SaveList,
            _ => return false,
        };
        *action.borrow_mut() = Some(asked);
        form::close(window, 1);
        true
    };
    form::run(owner, &Form { title: "그림 정보", layout: &LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    action.into_inner()
}
