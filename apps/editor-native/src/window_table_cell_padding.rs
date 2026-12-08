use super::*;
use crate::page_setup_dialog::{format_mm, parse_mm};
use jueony_editor_native::PageLength;

const TITLE: &str = "셀 안 여백";
const OUTER_TITLE: &str = "표 바깥 여백";
const OUTER_STALE: &str = "표 바깥 여백 창을 열었을 때의 대상이 변경되었습니다.";
const DEFAULT_TITLE: &str = "표 기본 안 여백";
const STALE: &str = "셀 안 여백 창을 열었을 때의 대상이 변경되었습니다.";

impl WindowState {
    pub(super) fn run_table_outer_margin(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let captured = self.preview.borrow().table_outer_margin_target();
        let Some((target, current)) = captured else {
            return self.set_notice(hwnd, "지원되는 HWP 또는 HWPX 본문 표의 셀 하나를 선택하세요.");
        };
        self.file_prompt.set(true);
        let value = crate::story_dialog::edit_single_line(hwnd, OUTER_TITLE,
            "왼쪽, 오른쪽, 위, 아래 (mm). 0~100 mm의 네 값을 입력하세요.", &display(current));
        self.file_prompt.set(false);
        let value = match value {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.active_document_tab() != tab || self.tsf_is_composing() {
            return self.set_notice(hwnd, OUTER_STALE);
        }
        let Some(Some(margin)) = parse_padding(&value) else {
            return self.set_notice(hwnd, "0~100 mm의 네 값을 쉼표로 구분해 입력하세요.");
        };
        self.run_edit_key(hwnd, |preview| match preview.apply_table_outer_margin(target, margin) {
            Ok(true) => preview.show_notice("표 바깥 여백을 적용했습니다."),
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => preview.show_notice(OUTER_STALE),
            Err(_) => preview.show_notice("표 배치 또는 원본 보존을 확인할 수 없어 적용하지 않았습니다."),
        });
    }

    /// 표마당: asks for a look and gives it to the table the caret is in.
    pub(super) fn run_table_gallery(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let Some(target) = self.preview.borrow().single_table_cell_target() else {
            return self.set_notice(hwnd, "표마당을 적용할 표의 셀 하나에 커서를 두세요.");
        };
        self.file_prompt.set(true);
        let look = crate::table_look_dialog::choose_table_look(hwnd);
        self.file_prompt.set(false);
        let Some(look) = look else { return };
        if self.active_document_tab() != tab || self.tsf_is_composing() {
            return self.set_notice(hwnd, "표마당 창을 열었을 때의 대상이 변경되었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.apply_table_look(target, look) {
            Ok(true) => preview.show_notice("표마당을 적용했습니다."),
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => preview.show_notice("표마당 창을 열었을 때의 대상이 변경되었습니다."),
            Err(_) => preview.show_notice("이 표의 테두리·배경은 바꿀 수 없어 표마당을 적용하지 않았습니다."),
        });
    }

    pub(super) fn run_table_padding(&self, hwnd: HWND, table_defaults: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let preview = self.preview.borrow();
        let (target, title, initial, message) = if table_defaults {
            let Some((target, current)) = preview.table_default_padding_target() else {
                drop(preview);
                return self.set_notice(hwnd, "지원되는 HWP 또는 HWPX 일반 본문 표의 셀 하나를 선택하세요.");
            };
            (target, DEFAULT_TITLE, display(current), "왼쪽, 오른쪽, 위, 아래 (mm). 기본값을 따르는 셀에 적용.".to_owned())
        } else {
            let Some((target, current)) = preview.table_cell_padding_target() else {
                drop(preview);
                return self.set_notice(hwnd, "HWPX 일반 본문 표의 셀 하나를 선택하세요.");
            };
            let initial = if current.custom { display(current.stored) } else { String::new() };
            (target, TITLE, initial, format!("왼쪽, 오른쪽, 위, 아래 (mm). 비우면 표 기본값 {}.", display(current.table_default)))
        };
        drop(preview);
        self.file_prompt.set(true);
        let value = crate::story_dialog::edit_single_line(hwnd, title, &message, &initial);
        self.file_prompt.set(false);
        let value = match value {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, STALE);
        }
        let Some(padding) = parse_padding(&value) else {
            return self.set_notice(hwnd, "0~100 mm의 네 값을 쉼표로 구분해 입력하세요.");
        };
        self.run_edit_key(hwnd, |preview| {
            let result = match (table_defaults, padding) {
                (true, Some(defaults)) => preview.apply_table_default_padding(target, defaults),
                (false, padding) => preview.apply_table_cell_padding(target, padding),
                (true, None) => return preview.show_notice("표 기본 안 여백의 네 값을 입력하세요."),
            };
            match result {
                Ok(true) => preview.show_notice(if table_defaults { "표 기본 안 여백을 적용했습니다." } else { "셀 안 여백을 적용했습니다." }),
                Ok(false) => {}
                Err(DocumentError::StaleVersion) => preview.show_notice(STALE),
                Err(_) => preview.show_notice("안 여백이 내용 공간 또는 지원 범위를 벗어났습니다."),
            }
        });
    }
}

fn display(units: [i16; 4]) -> String {
    units.map(|value| {
        let absolute = format_mm(PageLength(u32::from(value.unsigned_abs())));
        if value < 0 { format!("-{absolute}") } else { absolute }
    }).join(", ")
}

pub(super) fn parse_padding(value: &str) -> Option<Option<[i16; 4]>> {
    if value.trim().is_empty() {
        return Some(None);
    }
    let mut fields = value.split(',');
    let mut margins = [0; 4];
    for margin in &mut margins {
        let field = fields.next()?.trim();
        let parsed = parse_mm(field)?.0;
        if field.parse::<f64>().ok()? > 100.0 {
            return None;
        }
        *margin = i16::try_from(parsed).ok().filter(|&value| value <= 28346)?;
    }
    fields.next().is_none().then_some(Some(margins))
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::window_tabs_test::{click_table_cell, drive_single_line_dialog, edit_menu_enabled, shortcut};
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, SW_SHOWNOACTIVATE};

    #[test]
    fn native_g073_table_outer_margin_in_both_formats() {
        on_test_desktop("G073TableOuter", |_| {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph: anchor, byte: 0 };
            let table = editor.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
            let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
            let seed = editor.replace_cell_text(ReplaceCellText {
                version: table.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한🙂",
            }).unwrap().version;
            let hwpx = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
            let seed = editor.open_document(&hwpx).unwrap();
            let seed = editor.set_cell_fill(seed, cell, Some([18, 116, 177])).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let window = Window::create().unwrap();
            let owner = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(owner).unwrap();
            unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let page = || state.preview.borrow().page().unwrap().clone();
            let command = |menu| unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
            let menu = MenuCommand::TableOuterMargin;
            let input = "1, 2, 3, 4";
            let requested = parse_padding(input).unwrap().unwrap();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let bytes = editor.encode_document(seed, format).unwrap();
                let source = scratch.path().join(format!("source.{ext}"));
                std::fs::write(&source, &bytes).unwrap();
                let initial = editor.open_file(source.clone()).unwrap();
                let before = editor.page_layout(initial, 0..1).unwrap().pages.remove(0);
                state.open_document_path(owner, source.clone());
                click_table_cell(&window, 0, 0, false);
                assert!(edit_menu_enabled(owner, menu));
                let original = stamp();
                drive_single_line_dialog(&window, menu, OUTER_TITLE, None, None);
                drive_single_line_dialog(&window, menu, OUTER_TITLE, Some(input), Some(|hwnd| {
                    let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) };
                    state.preview.borrow_mut().move_table_cell(false);
                }));
                assert_eq!(state.preview.borrow().notice(), Some(OUTER_STALE));
                assert_eq!(stamp(), original);
                click_table_cell(&window, 0, 0, false);
                let (target, _) = state.preview.borrow().table_outer_margin_target().unwrap();
                let moved = scratch.path().join(format!("moved.{ext}"));
                std::fs::rename(&source, &moved).unwrap();
                std::fs::write(&source, &bytes).unwrap();
                assert_eq!(state.preview.borrow_mut().apply_table_outer_margin(target, requested), Err(DocumentError::StaleVersion));
                std::fs::rename(&source, scratch.path().join(format!("replacement.{ext}"))).unwrap();
                std::fs::rename(moved, &source).unwrap();
                command(MenuCommand::Undo);
                assert_eq!(stamp(), original);
                assert_eq!(page(), before);
                drive_single_line_dialog(&window, menu, OUTER_TITLE, Some(input), None);
                assert_eq!(stamp().revision, original.revision + 1, "{format:?}: {:?}", state.preview.borrow().notice());
                let applied = page();
                command(MenuCommand::Undo);
                assert_eq!(page(), before);
                let undone = stamp();
                command(MenuCommand::Undo);
                assert_eq!(stamp(), undone);
                command(MenuCommand::Redo);
                assert_eq!(page(), applied);
                let output = scratch.path().join(format!("changed.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = editor.open_file(output).unwrap();
                assert_eq!(editor.page_layout(saved, 0..1).unwrap().pages[0], applied);
                assert_eq!(editor.table_outer_margin(saved, table.table), Ok(requested));
                assert_eq!(editor.table_default_padding(saved, table.table), editor.table_default_padding(initial, table.table));
                assert_eq!(editor.cell_fill(saved, cell), Ok(Some([18, 116, 177])));
                assert_eq!(editor.cell_paragraph(saved, cell), Ok("한🙂"));
                assert_eq!(editor.table_cell_size(saved, cell), editor.table_cell_size(initial, cell));
                assert_eq!(std::fs::read(source).unwrap(), bytes);
            }
        });
    }

    #[test]
    fn native_table_default_padding_reflows_only_inheriting_cells() {
        const INHERITED: &str = "상속 가나다라 마바사 아자차 카타파하 가나다라 마바사";
        const CUSTOM: &str = "개별";
        const DEFAULTS: &str = "14, 14, 4, 2";
        on_test_desktop("TableDefaultPadding", |_| {
            let mut editor = jueony_editor_native::open();
            let anchor = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let mut seeded = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(24003),
            ).unwrap().version;
            let table = editor.tables(seeded, anchor).unwrap()[0];
            for (column, replacement) in [(0, INHERITED), (1, CUSTOM)] {
                let paragraph = CellParagraph { table, row: 0, column, paragraph: 0 };
                seeded = editor.replace_cell_text(ReplaceCellText {
                    version: seeded, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let scratch = tempfile::tempdir().unwrap();
            let hwp = scratch.path().join("source.hwp");
            let hwp_bytes = editor.encode_document(seeded, DocumentFormat::Hwp).unwrap();
            std::fs::write(&hwp, &hwp_bytes).unwrap();
            let seeded = editor.open_document(&editor.encode_document(seeded, DocumentFormat::Hwpx).unwrap()).unwrap();
            let table = editor.tables(seeded, anchor).unwrap()[0];
            let inherited = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let custom = CellParagraph { column: 1, ..inherited };
            let seeded = editor.set_table_cell_padding(seeded, custom, parse_padding("2, 3, 1, 1").unwrap()).unwrap();
            let input = scratch.path().join("source.hwpx");
            let bytes = editor.encode_document(seeded, DocumentFormat::Hwpx).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let seeded = editor.open_document(&bytes).unwrap();
            let defaults = editor.table_default_padding(seeded, table).unwrap();
            let old_inherited = editor.table_cell_padding(seeded, inherited).unwrap();
            let old_custom = editor.table_cell_padding(seeded, custom).unwrap();
            assert!(!old_inherited.custom && old_custom.custom);

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let menu = MenuCommand::TableDefaultPadding;
            state.open_document_path(hwnd, hwp.clone());
            click_table_cell(&window, 0, 0, false);
            assert!(!edit_menu_enabled(hwnd, menu));
            state.open_document_path(hwnd, input.clone());
            click_table_cell(&window, 0, 0, false);
            assert!(edit_menu_enabled(hwnd, menu));

            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let current = || state.preview.borrow().table_cell_padding_target().unwrap().1.table_default;
            let runs = || state.preview.borrow().page().unwrap().text.iter()
                .map(|run| (run.text.clone(), run.bounds)).collect::<Vec<_>>();
            let original = stamp();
            let before = runs();
            let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
            drive_single_line_dialog(&window, menu, DEFAULT_TITLE, None, None);
            drive_single_line_dialog(&window, menu, DEFAULT_TITLE, Some("100, 100, 1, 1"), None);
            drive_single_line_dialog(&window, menu, DEFAULT_TITLE, Some(DEFAULTS), Some(|hwnd| {
                let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) };
                state.preview.borrow_mut().move_table_cell(false);
            }));
            assert_eq!(state.preview.borrow().notice(), Some(STALE));
            command(MenuCommand::Undo);
            assert_eq!(stamp(), original);
            assert_eq!(runs(), before);
            assert_eq!(current(), defaults);

            click_table_cell(&window, 0, 0, false);
            drive_single_line_dialog(&window, menu, DEFAULT_TITLE, Some(DEFAULTS), None);
            let changed = parse_padding(DEFAULTS).unwrap().unwrap();
            assert_eq!(stamp().revision, original.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(current(), changed);
            let after = runs();
            let x = |items: &[(String, jueony_editor_native::PageRect)], prefix: &str| {
                items.iter().find(|(text, _)| text.starts_with(prefix)).unwrap().1.x
            };
            assert!(x(&after, "상속") > x(&before, "상속"));
            assert!((x(&after, CUSTOM) - x(&before, CUSTOM)).abs() < 0.2);
            assert!(after.len() > before.len(), "before={before:?}, after={after:?}");
            command(MenuCommand::Undo);
            assert_eq!(runs(), before);
            let undone = stamp();
            command(MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            command(MenuCommand::Redo);
            assert_eq!(runs(), after);

            let output = scratch.path().join("result.hwpx");
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.table_default_padding(reopened, table), Ok(changed));
            for (cell, prior, content) in [(inherited, old_inherited, INHERITED), (custom, old_custom, CUSTOM)] {
                assert_eq!(editor.table_cell_padding(reopened, cell).unwrap(),
                    jueony_editor_native::CellPadding { table_default: changed, ..prior });
                assert_eq!(editor.cell_paragraph(reopened, cell), Ok(content));
                assert_eq!(editor.table_cell_size(reopened, cell), editor.table_cell_size(seeded, cell));
            }
            let layout = editor.page_layout(reopened, 0..1).unwrap();
            let reopened_runs: Vec<_> = layout.pages[0].text.iter().map(|run| (run.text.clone(), run.bounds)).collect();
            assert_eq!(reopened_runs.len(), after.len());
            for ((on_screen, visible), (saved, reopened)) in after.iter().zip(reopened_runs) {
                assert_eq!(on_screen, &saved);
                assert!((visible.x - reopened.x).abs() < 0.2 && (visible.y - reopened.y).abs() < 0.2);
            }
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            assert_eq!(std::fs::read(hwp).unwrap(), hwp_bytes);
        });
    }

    #[test]
    fn native_g046_hwp_defaults_keep_fixed_grid_custom_cell_and_following_origin() {
        on_test_desktop("G046HwpDefaults", |_| {
            let mut editor = jueony_editor_native::open();
            let anchor = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph: anchor, byte: 0 };
            let blank = editor.create_document().unwrap();
            let with_body = editor.paste_body(blank, at, at, "\nFollowing").unwrap().version;
            let created = editor.insert_table_with_width(with_body, at, 2, 2, PageLength(24000)).unwrap();
            let table = created.table;
            let inherited = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let custom = CellParagraph { column: 1, ..inherited };
            let (width, _) = editor.table_cell_size(created.version, inherited).unwrap();
            let mut seed = editor.set_table_cell_size(created.version, inherited, (width, PageLength(11000))).unwrap();
            for (paragraph, replacement) in [(inherited, "상속 가나다라 마바사 아자차 카타파하 가나다라 마바사"), (custom, "Custom")] {
                seed = editor.replace_cell_text(ReplaceCellText {
                    version: seed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let hwpx = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
            let seed = editor.open_document(&hwpx).unwrap();
            let seed = editor.set_table_cell_padding(seed, custom, Some([400, 500, 100, 200])).unwrap();
            let seed = editor.set_cell_fill(seed, custom, Some([18, 116, 177])).unwrap();
            let original = editor.encode_document(seed, DocumentFormat::Hwp).unwrap();
            let input = editor.open_document(&original).unwrap();
            let old = editor.table_default_padding(input, table).unwrap();
            let before = editor.page_layout(input, 0..1).unwrap().pages.remove(0);

            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join("source.hwp");
            std::fs::write(&path, &original).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            state.open_document_path(hwnd, path.clone());
            click_table_cell(&window, 0, 0, false);
            let menu = MenuCommand::TableDefaultPadding;
            assert!(edit_menu_enabled(hwnd, menu));
            assert!(!edit_menu_enabled(hwnd, MenuCommand::TableCellPadding));
            let stamp = || state.preview.borrow().page_with_version().unwrap().0;
            let current = || state.preview.borrow().table_default_padding_target().unwrap().1;
            let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
            let original_version = stamp();
            for value in [None, Some("100, 100, 0, 0")] {
                drive_single_line_dialog(&window, menu, DEFAULT_TITLE, value, None);
                assert_eq!(stamp(), original_version);
            }
            let mut counts = Vec::new();
            for (step, text) in ["13.406, 13.758, 0.706, 0.529", "0, 0, 0, 0"].into_iter().enumerate() {
                let prior = current();
                let version = stamp();
                drive_single_line_dialog(&window, menu, DEFAULT_TITLE, Some(text), None);
                assert_eq!(stamp().revision, version.revision + 1, "{:?}", state.preview.borrow().notice());
                let expected = parse_padding(text).unwrap().unwrap();
                assert_eq!(current(), expected);
                command(MenuCommand::Undo);
                assert_eq!(current(), prior);
                command(MenuCommand::Redo);
                assert_eq!(current(), expected);
                let copy = scratch.path().join(format!("result-{step}.hwp"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = editor.open_file(copy).unwrap();
                assert_eq!(editor.table_default_padding(saved, table), Ok(expected));
                assert_eq!(editor.cell_fill(saved, custom), Ok(Some([18, 116, 177])));
                let layout = editor.page_layout(saved, 0..1).unwrap().pages.remove(0);
                assert_eq!(layout.tables, before.tables);
                assert_eq!(layout.cell_backgrounds[0].1, before.cell_backgrounds[0].1);
                for row in 0..2 {
                    for column in 0..2 {
                        let cell = CellParagraph { row, column, ..inherited };
                        assert_eq!(editor.table_cell_size(saved, cell), editor.table_cell_size(input, cell));
                    }
                }
                let find = |page: &jueony_editor_native::DocumentPage, text: &str| {
                    page.text.iter().find(|run| run.text == text).unwrap().clone()
                };
                assert_eq!(find(&layout, "Following"), find(&before, "Following"));
                assert_eq!(find(&layout, "Custom").bounds.x, find(&before, "Custom").bounds.x);
                assert_eq!(&layout, state.preview.borrow().page().unwrap());
                counts.push(layout.text.len());
            }
            assert_eq!(current(), [0; 4]);
            assert_ne!(old, [0; 4]);
            assert!(counts[0] > counts[1], "{counts:?}");
            assert_eq!(std::fs::read(path).unwrap(), original);
        });
    }

    #[test]
    fn native_hwpx_cell_padding_preserves_content_history_and_inactive_margins() {
        const CUSTOM: &str = "3, 4, 2, 1";
        on_test_desktop("CellPadding", |_| {
            let custom = parse_padding(CUSTOM).unwrap().unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let anchor = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let mut version = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(24003),
            ).unwrap().version;
            let table = editor.tables(version, anchor).unwrap()[0];
            for (column, replacement) in [(0, "선택"), (1, "이웃")] {
                let paragraph = CellParagraph { table, row: 0, column, paragraph: 0 };
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let input = scratch.path().join("input.hwpx");
            let hwp = scratch.path().join("input.hwp");
            let hwp_bytes = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
            let editable_hwpx = editor.open_document(&editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
            let precise_defaults = [141, 143, 145, 147];
            let editable_hwpx = editor.set_table_default_padding(editable_hwpx, table, precise_defaults).unwrap();
            let bytes = editor.encode_document(editable_hwpx, DocumentFormat::Hwpx).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            std::fs::write(&hwp, &hwp_bytes).unwrap();
            let menu = MenuCommand::TableCellPadding;
            state.open_document_path(hwnd, hwp.clone());
            click_table_cell(&window, 0, 0, false);
            assert!(!edit_menu_enabled(hwnd, menu));
            let imported = editor.open_document(&hwp_bytes).unwrap();
            let hwp_cell = CellParagraph { table: editor.tables(imported, anchor).unwrap()[0], row: 0, column: 0, paragraph: 0 };
            assert_eq!(editor.set_table_cell_padding(imported, hwp_cell, Some(custom)), Err(DocumentError::Unsupported));
            assert_eq!(editor.undo(imported), Err(DocumentError::HistoryUnavailable));

            state.open_document_path(hwnd, input.clone());
            click_table_cell(&window, 0, 0, false);
            assert!(edit_menu_enabled(hwnd, menu), "{:?}", state.preview.borrow().notice());
            let (cell_padding, _) = state.preview.borrow().table_cell_padding_target().unwrap();
            let (default_padding, _) = state.preview.borrow().table_default_padding_target().unwrap();
            let unchanged = state.preview.borrow().page_with_version().unwrap().0;
            let moved = scratch.path().join("original-moved.hwpx");
            std::fs::rename(&input, &moved).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            assert_eq!(state.preview.borrow_mut().apply_table_cell_padding(cell_padding, Some(custom)), Err(DocumentError::StaleVersion));
            assert_eq!(state.preview.borrow_mut().apply_table_default_padding(default_padding, custom), Err(DocumentError::StaleVersion));
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, unchanged);
            assert!(!state.preview.borrow().has_unsaved_changes());
            std::fs::rename(&input, scratch.path().join("replacement.hwpx")).unwrap();
            std::fs::rename(moved, &input).unwrap();
            state.open_document_path(hwnd, input.clone());
            click_table_cell(&window, 0, 0, false);
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let original = version();
            let selected = || state.preview.borrow().table_cell_padding_target().unwrap().1;
            let initial = selected();
            assert_eq!(initial.table_default, precise_defaults);
            let x = || state.preview.borrow().page().unwrap().text.iter()
                .find(|run| run.text == "선택").unwrap().bounds.x;
            let before = x();
            let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
            drive_single_line_dialog(&window, menu, TITLE, None, None);
            drive_single_line_dialog(&window, menu, TITLE, Some(""), None);
            drive_single_line_dialog(&window, menu, TITLE, Some("100, 100, 0, 0"), None);
            command(MenuCommand::Undo);
            assert_eq!(version(), original);
            assert_eq!(selected(), initial);
            drive_single_line_dialog(&window, menu, TITLE, Some(CUSTOM), Some(|hwnd| {
                let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState) };
                state.preview.borrow_mut().move_table_cell(false);
            }));
            assert_eq!(state.preview.borrow().notice(), Some(STALE));
            assert_eq!(version(), original);
            click_table_cell(&window, 0, 0, false);
            shortcut(state, hwnd, VK_F5.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert!(!edit_menu_enabled(hwnd, menu));
            click_table_cell(&window, 0, 0, false);
            shortcut(state, hwnd, VK_F5.0, false, false);
            assert!(!state.preview.borrow().cell_view_overlay().1.is_empty());
            drive_single_line_dialog(&window, menu, TITLE, Some(CUSTOM), None);
            assert_eq!(version().revision, original.revision + 1, "{:?}", state.preview.borrow().notice());
            let applied = selected();
            assert!(applied.custom);
            assert_eq!(applied.stored, custom);
            assert_eq!(applied.table_default, precise_defaults);
            assert!(!state.preview.borrow().cell_view_overlay().1.is_empty());
            assert!(x() > before);
            command(MenuCommand::Undo);
            let undone = version();
            command(MenuCommand::Undo);
            assert_eq!(version(), undone);
            command(MenuCommand::Redo);
            click_table_cell(&window, 0, 0, false);
            assert_eq!(selected(), applied);
            let custom_path = scratch.path().join("custom.hwpx");
            state.preview.borrow_mut().save_new_file(custom_path.clone()).unwrap();
            let custom_version = editor.open_file(custom_path).unwrap();
            let table = editor.tables(custom_version, anchor).unwrap()[0];
            let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            assert_eq!(editor.table_cell_padding(custom_version, first), Ok(applied));
            let reopened_x = editor.page_layout(custom_version, 0..1).unwrap().pages[0].text.iter()
                .find(|run| run.text == "선택").unwrap().bounds.x;
            assert!((reopened_x - x()).abs() < 0.2);
            let before_one_side = version();
            let fields = display(applied.stored);
            drive_single_line_dialog(&window, menu, TITLE, Some(&fields), None);
            assert_eq!(version(), before_one_side);
            assert!(!state.preview.borrow().has_unsaved_changes());
            let (_, rest) = fields.split_once(',').unwrap();
            let left_only = format!("3.007,{rest}");
            drive_single_line_dialog(&window, menu, TITLE, Some(&left_only), None);
            assert_eq!(version().revision, before_one_side.revision + 1);
            let mut adjusted = applied;
            adjusted.stored[0] = parse_mm("3.007").unwrap().0 as i16;
            assert_eq!(selected(), adjusted);
            let one_side_path = scratch.path().join("one-side.hwpx");
            state.preview.borrow_mut().save_new_file(one_side_path.clone()).unwrap();
            let one_side = editor.open_file(one_side_path).unwrap();
            assert_eq!(editor.table_cell_padding(one_side, first), Ok(adjusted));
            let neighbor = CellParagraph { column: 1, ..first };
            assert_eq!(editor.table_cell_padding(one_side, neighbor), editor.table_cell_padding(custom_version, neighbor));
            assert_eq!(editor.cell_paragraph(one_side, first), Ok("선택"));
            assert_eq!(editor.cell_paragraph(one_side, neighbor), Ok("이웃"));
            command(MenuCommand::Undo);
            assert_eq!(selected(), applied);
            drive_single_line_dialog(&window, menu, TITLE, Some(""), None);
            let restored = selected();
            assert!(!restored.custom);
            assert_eq!(restored.stored, custom);
            assert_eq!(restored.table_default, initial.table_default);
            assert!((x() - before).abs() < 0.2);
            command(MenuCommand::Undo);
            click_table_cell(&window, 0, 0, false);
            assert_eq!(selected(), applied);
            command(MenuCommand::Redo);
            let reverted = scratch.path().join("inherited.hwpx");
            state.preview.borrow_mut().save_new_file(reverted.clone()).unwrap();
            let reopened = editor.open_file(reverted).unwrap();
            assert_eq!(editor.table_cell_padding(reopened, first), Ok(restored));
            let baseline = editor.open_document(&bytes).unwrap();
            for (column, value) in [(0, "선택"), (1, "이웃")] {
                let cell = CellParagraph { column, ..first };
                assert_eq!(editor.cell_paragraph(reopened, cell), Ok(value));
                assert_eq!(editor.table_cell_size(reopened, cell), editor.table_cell_size(baseline, cell));
                if column == 1 {
                    assert_eq!(editor.table_cell_padding(reopened, cell), editor.table_cell_padding(baseline, cell));
                    assert_eq!(editor.table_cell_padding(custom_version, cell), editor.table_cell_padding(baseline, cell));
                }
            }
            let merged = editor.edit_table_span(baseline, first.table, TableSpanEdit::Merge {
                start: (0, 0), end: (0, 1),
            }).unwrap();
            let merged_bytes = editor.encode_document(merged, DocumentFormat::Hwpx).unwrap();
            let complex = editor.open_document(&merged_bytes).unwrap();
            let table = editor.tables(complex, anchor).unwrap()[0];
            let cell = CellParagraph { table, ..first };
            let before = editor.encode_document(complex, DocumentFormat::Hwpx).unwrap();
            assert_eq!(editor.set_table_cell_padding(complex, cell, Some(custom)), Err(DocumentError::Unsupported));
            assert_eq!(editor.undo(complex), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.encode_document(complex, DocumentFormat::Hwpx).unwrap(), before);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            assert_eq!(std::fs::read(hwp).unwrap(), hwp_bytes);
        });
    }
}
