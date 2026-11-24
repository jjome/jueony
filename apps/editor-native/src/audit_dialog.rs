use jueony_editor_native::layout_audit::projected_cells::{Kind, Report};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::{Error, PCWSTR},
};

const LIST: i32 = 440;
const CANCELLED: isize = 1;
const SELECTED: isize = 2;

pub(super) fn choose(hwnd: HWND, report: &Report) -> windows::core::Result<Option<usize>> {
    let mut labels = Vec::new();
    for issue in &report.issues {
        let cell = &issue.cell;
        let kind = match &issue.kind {
            Kind::Overlap { .. } => "셀 겹침",
            Kind::TextOutside { .. } => "글줄 넘침",
        };
        let label = format!("{}쪽 · {} · {}행 {}열 · 중첩 {}",
            issue.page_index + 1, kind, cell.rows.start + 1, cell.columns.start + 1,
            cell.owner.ancestors.len());
        labels.push(label.encode_utf16().chain([0]).collect::<Vec<_>>());
    }
    let template = template(if report.limited { "표 셀 검사 (일부만 검사됨)" } else { "표 셀 검사" });
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let result = unsafe { DialogBoxIndirectParamW(
        Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(hwnd), Some(dialog),
        LPARAM((&labels as *const Vec<Vec<u16>>) as isize),
    ) };
    match result {
        CANCELLED => Ok(None),
        result if result >= SELECTED && (result - SELECTED) < labels.len() as isize =>
            Ok(Some((result - SELECTED) as usize)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            let labels = unsafe { &*(lparam.0 as *const Vec<Vec<u16>>) };
            if let Ok(list) = unsafe { GetDlgItem(Some(hwnd), LIST) } {
                for label in labels {
                    unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))); }
                }
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None); }
                1
            } else {
                let _ = unsafe { EndDialog(hwnd, CANCELLED) };
                0
            }
        }
        WM_COMMAND => {
            let id = wparam.0 as u16 as i32;
            if id == IDCANCEL.0 {
                let _ = unsafe { EndDialog(hwnd, CANCELLED) };
                return 1;
            }
            if id == IDOK.0 || (id == LIST && (wparam.0 >> 16) as u32 == LBN_DBLCLK) {
                if let Ok(list) = unsafe { GetDlgItem(Some(hwnd), LIST) } {
                    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                    if row >= 0 { let _ = unsafe { EndDialog(hwnd, SELECTED + row) }; }
                }
                return 1;
            }
            0
        }
        WM_CLOSE => {
            let _ = unsafe { EndDialog(hwnd, CANCELLED) };
            1
        }
        _ => 0,
    }
}

fn template(title: &str) -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut words = vec![style as u16, (style >> 16) as u16, 0, 0, 3, 0, 0, 250, 148, 0, 0];
    words.extend(title.encode_utf16().chain([0, 9]));
    words.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, label) in [
        (LIST as u16, 0x0083, [8, 8, 234, 108], (WS_TABSTOP | WS_BORDER | WS_VSCROLL).0 | LBS_NOTIFY as u32, ""),
        (IDOK.0 as u16, 0x0080, [130, 122, 54, 17], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "이동"),
        (IDCANCEL.0 as u16, 0x0080, [188, 122, 54, 17], WS_TABSTOP.0, "닫기"),
    ] {
        if words.len() % 2 != 0 { words.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(bounds);
        words.extend([id, 0xffff, class]);
        words.extend(label.encode_utf16().chain([0, 0]));
    }
    words.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16)).collect()
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::layout_audit::projected_cells::{Cell, Issue};
    use rhwp_wrap::{BodyParagraph, ProjectedTableOwner, Rect};
    use windows::core::w;

    #[test]
    fn audit_dialog_moves_to_the_chosen_list_row() {
        super::super::on_test_desktop("AuditCells", |_| {
            let owner = unsafe { CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Audit test"), WS_OVERLAPPEDWINDOW,
                0, 0, 200, 120, None, None, None, None,
            ) }.unwrap();
            let bounds = Rect { x: 2.0, y: 3.0, width: 20.0, height: 18.0 };
            let issues = (0..2).map(|row| Issue {
                page_index: 0,
                cell: Cell {
                    owner: ProjectedTableOwner { anchor: BodyParagraph { section: 0, paragraph: 0 },
                        ancestors: Vec::new(), control: 0 },
                    model_cell: row as usize, rows: row..row + 1, columns: 0..1, bounds,
                },
                kind: Kind::TextOutside { paragraph: 0, characters: 0..1, bounds },
            }).collect();
            let report = Report { issues, limited: false };
            assert_ne!(unsafe { SetTimer(Some(owner), 1, 10, Some(select_second)) }, 0);
            let result = choose(owner, &report);
            let _ = unsafe { KillTimer(Some(owner), 1) };
            unsafe { DestroyWindow(owner) }.unwrap();
            assert_eq!(result.unwrap(), Some(1));
        });
    }

    unsafe extern "system" fn select_second(owner: HWND, _: u32, _: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner { return; }
        let Ok(list) = (unsafe { GetDlgItem(Some(dialog), LIST) }) else { return };
        unsafe {
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(1)), None);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
        }
    }
}
