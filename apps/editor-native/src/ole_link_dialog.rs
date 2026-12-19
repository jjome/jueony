//! OLE 연결: the document's linked OLE objects with their sources, and 지금 업데이트, 원본 열기,
//! 원본 변경 and 연결 끊기.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;

use crate::hangul_dialog::{Control, Kind, Layout, c};
use crate::picture_form::{self as form, Form};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OleLinkAction {
    Update(usize),
    UpdateAll,
    Open(usize),
    Change(usize),
    Break(usize),
    /// 자동 or 수동 업데이트 of one link.
    Mode(usize, bool),
}

const LIST: u16 = 11440;
const SOURCE: u16 = 11441;
const UPDATE: u16 = 11442;
const UPDATE_ALL: u16 = 11443;
const OPEN: u16 = 11444;
const CHANGE: u16 = 11445;
const BREAK: u16 = 11446;
const AUTOMATIC: u16 = 11447;

static LAYOUT: Layout = Layout { width: 520, height: 260, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 10] = [
    c(AUTOMATIC, Kind::Check, [396, 218, 116, 22], "자동 업데이트(&M)"),
    c(2, Kind::DefaultButton, [396, 11, 112, 28], "닫기"),
    c(UPDATE, Kind::Button, [396, 45, 112, 28], "지금 업데이트(&U)"),
    c(UPDATE_ALL, Kind::Button, [396, 79, 112, 28], "모두 업데이트(&A)"),
    c(OPEN, Kind::Button, [396, 113, 112, 28], "원본 열기(&O)"),
    c(CHANGE, Kind::Button, [396, 147, 112, 28], "원본 변경(&N)..."),
    c(BREAK, Kind::Button, [396, 181, 112, 28], "연결 끊기(&B)..."),
    c(0, Kind::Label, [16, 14, 360, 20], "연결 목록 (원본 · 종류 · 업데이트)"),
    c(LIST, Kind::List, [16, 38, 364, 160], ""),
    c(SOURCE, Kind::Status, [16, 206, 364, 44], ""),
];

/// Shows the links; each is its source path and whether it updates by itself when the document
/// opens. `chosen` starts on that row.
pub(crate) fn show(owner: HWND, sources: &[(String, bool)], chosen: usize) -> Option<OleLinkAction> {
    let action: RefCell<Option<OleLinkAction>> = RefCell::new(None);
    let refresh = |window: HWND| {
        let row = form::list_row(window, LIST).and_then(|row| sources.get(row));
        form::set_text(window, SOURCE, &row.map(|(source, _)| format!("원본: {source}")).unwrap_or_default());
        form::set_checked(window, AUTOMATIC, row.is_some_and(|(_, automatic)| *automatic));
        for id in [UPDATE, OPEN, CHANGE, BREAK, AUTOMATIC] {
            form::enable(window, id, row.is_some());
        }
    };
    let open = |window: HWND| {
        let rows: Vec<String> = sources.iter().map(|(source, automatic)| {
            let name = source.rsplit(['\\', '/']).next().unwrap_or(source);
            let kind = name.rsplit_once('.').map_or("파일", |(_, extension)| extension).to_uppercase();
            format!("{name} · {kind} · {}", if *automatic { "자동" } else { "수동" })
        }).collect();
        form::fill_list(window, LIST, &rows, Some(chosen.min(rows.len().saturating_sub(1))));
        refresh(window);
    };
    let command = |window: HWND, id: u16, code: u16| {
        let row = form::list_row(window, LIST);
        let asked = match (id, code, row) {
            (LIST, 1, _) => {
                refresh(window);
                return true;
            }
            (UPDATE, 0, Some(row)) => OleLinkAction::Update(row),
            (UPDATE_ALL, 0, _) => OleLinkAction::UpdateAll,
            (OPEN, 0, Some(row)) | (LIST, 2, Some(row)) => OleLinkAction::Open(row),
            (CHANGE, 0, Some(row)) => OleLinkAction::Change(row),
            (BREAK, 0, Some(row)) => OleLinkAction::Break(row),
            (AUTOMATIC, 0, Some(row)) => OleLinkAction::Mode(row, form::checked(window, AUTOMATIC)),
            _ => return false,
        };
        *action.borrow_mut() = Some(asked);
        form::close(window, 1);
        true
    };
    form::run(owner, &Form { title: "연결", layout: &LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    action.into_inner()
}
