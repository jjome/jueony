//! Jueony 정보: the version, build and engine, and the notices shipped with the program.

use std::cell::Cell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::form_dialog::{self as form, Form, Reply};
use crate::hangul_dialog::{Control, Decor, Kind, Layout, c};
use crate::license_notices::NoticeView;

const OK: u16 = IDOK.0 as u16;
const FACTS: u16 = 4401;
const NOTICES: u16 = 4402;
const VIEW: u16 = 4403;
/// The pinned engine's version (`build/rhwp-wrap/pinned-rhwp`).
const ENGINE: &str = "rhwp 0.8.7 (Jueony에서 고침)";

static LAYOUT: Layout = Layout { width: 460, height: 396, controls: &CONTROLS, decor: &[Decor::Frame([16, 190, 428, 150])] };

static CONTROLS: [Control; 6] = [
    c(4400, Kind::Section, [16, 16, 428, 16], "Jueony"),
    c(FACTS, Kind::Status, [24, 42, 412, 120], ""),
    c(4404, Kind::Label, [16, 164, 428, 22], "이용허락과 제3자 소프트웨어 고지"),
    c(NOTICES, Kind::List, [17, 191, 426, 148], ""),
    c(VIEW, Kind::Button, [16, 354, 110, 28], "고지 보기(&V)..."),
    c(OK, Kind::DefaultButton, [364, 354, 80, 28], "확인"),
];

fn facts() -> String {
    let built = std::env::current_exe().ok().and_then(|path| std::fs::metadata(path).ok()).and_then(|file| file.modified().ok())
        .map(crate::document_info::local_time).unwrap_or_else(|| "알 수 없음".to_owned());
    let kind = if cfg!(debug_assertions) { "개발용" } else { "배포용" };
    format!(
        "HWP와 HWPX 문서를 만들고 고치는 Windows 편집기\n\n버전: {}\n빌드: {built} ({kind}, 64비트)\n문서 엔진: {ENGINE}\n\n한글과 한컴오피스는 한글과컴퓨터의 상표이며, 이 프로그램은 한글과컴퓨터와 관계가 없습니다.",
        env!("CARGO_PKG_VERSION"),
    )
}

/// Shows the dialog; returns the notice to open, if one was chosen.
pub(crate) fn show(owner: HWND) -> Option<NoticeView> {
    let chosen = Cell::new(None);
    form::run(owner, &Form {
        title: "Jueony 정보",
        layout: &LAYOUT,
        tabs: &[],
        start: &|window| {
            form::set_text(window, FACTS, &facts());
            form::fill_list(window, NOTICES, &NoticeView::ALL.map(|view| view.title().to_owned()));
        },
        command: &|window, id, code| match (id, code) {
            (VIEW, 0) | (NOTICES, 2) => {
                chosen.set(form::selected_row(window, NOTICES).and_then(|row| NoticeView::ALL.get(row).copied()));
                Reply::Close(1)
            }
            (OK, 0) => Reply::Close(0),
            _ => Reply::Pass,
        },
    });
    chosen.get()
}
