//! 도움말: Jueony's help pages with a search field, kept in the program; nothing is fetched.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};

use crate::form_dialog::{self as form, Form, Reply};
use crate::hangul_dialog::{Control, Decor, Kind, Layout, c, field};
use crate::help_pages::{HELP_PAGES, find};

const FIND: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const QUERY: u16 = 4501;
const PAGES: u16 = 4502;
const TITLE: u16 = 4503;
const TEXT: u16 = 4504;
const ALL: u16 = 4505;
const COUNT: u16 = 4506;

static LAYOUT: Layout = Layout { width: 780, height: 560, controls: &CONTROLS, decor: &[Decor::Frame([12, 52, 226, 456])] };

static CONTROLS: [Control; 9] = [
    c(4500, Kind::Label, [16, 15, 60, 24], "찾을 낱말"),
    field(QUERY, [82, 18, 150, 18], ""),
    c(FIND, Kind::DefaultButton, [246, 13, 70, 28], "찾기(&F)"),
    c(ALL, Kind::Button, [322, 13, 90, 28], "모두 보기"),
    c(COUNT, Kind::Label, [424, 15, 230, 24], ""),
    c(PAGES, Kind::List, [13, 53, 224, 454], ""),
    c(TITLE, Kind::Section, [252, 54, 512, 18], "도움말              "),
    c(TEXT, Kind::TextArea, [254, 84, 508, 422], ""),
    c(CLOSE, Kind::Button, [688, 520, 80, 28], "닫기"),
];

fn show_page(window: HWND, found: &[usize]) {
    let page = form::selected_row(window, PAGES).and_then(|row| found.get(row)).map(|index| &HELP_PAGES[*index]);
    form::set_text(window, TITLE, page.map_or("", |page| page.title));
    form::set_text(window, TEXT, page.map_or("", |page| page.text));
}

fn search(window: HWND, found: &RefCell<Vec<usize>>) {
    let query = form::text(window, QUERY);
    let pages = find(&query);
    form::fill_list(window, PAGES, &pages.iter().map(|index| HELP_PAGES[*index].title.to_owned()).collect::<Vec<_>>());
    let count = if query.trim().is_empty() { String::new() } else if pages.is_empty() { "찾은 도움말이 없습니다.".to_owned() } else { format!("{}개를 찾았습니다.", pages.len()) };
    form::set_text(window, COUNT, &count);
    show_page(window, &pages);
    found.replace(pages);
}

pub(crate) fn show(owner: HWND) {
    let found: RefCell<Vec<usize>> = RefCell::new(Vec::new());
    form::run(owner, &Form {
        title: "Jueony 도움말",
        layout: &LAYOUT,
        tabs: &[],
        start: &|window| {
            form::read_only(window, TEXT);
            search(window, &found);
        },
        command: &|window, id, code| match (id, code) {
            (FIND, 0) => {
                // Enter in the list opens its page; elsewhere it searches.
                if form::item(window, PAGES) == Some(unsafe { GetFocus() }) {
                    show_page(window, &found.borrow());
                } else {
                    search(window, &found);
                }
                Reply::Done
            }
            (ALL, 0) => {
                form::set_text(window, QUERY, "");
                search(window, &found);
                Reply::Done
            }
            (PAGES, 1) => {
                show_page(window, &found.borrow());
                Reply::Done
            }
            (CLOSE, 0) => Reply::Close(0),
            _ => Reply::Pass,
        },
    });
}
