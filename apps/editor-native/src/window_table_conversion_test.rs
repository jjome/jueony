use super::*;
use jueony_editor_native::{CellParagraph, DocumentFormat, Paragraph, ReplaceText, TextRange};
use std::io::{Cursor, Read, Write};
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const NEIGHBOR: Paragraph = Paragraph { section: 0, index: 2 };
const TAB: &str = r#"<hp:tab width="0" leader="0" type="1"/>"#;
const ROWS: [&str; 2] = ["가😀\t\t끝", "\t둘째\t"];

fn fixture(source: &mut jueony_editor_native::Jueony, ragged: bool, with_note: bool) -> Vec<u8> {
    let fresh = source.create_document().unwrap();
    let body = source.replace_text(ReplaceText {
        version: fresh, range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "ROWFIRSTROWSECOND이웃 그대로",
    }).unwrap();
    let split = source.split_paragraph(body, TextPosition { paragraph: FIRST, byte: "ROWFIRST".len() }).unwrap();
    let split = source.split_paragraph(split.version, TextPosition { paragraph: SECOND, byte: "ROWSECOND".len() }).unwrap();
    let version = if with_note {
        source.add_body_note(split.version, TextPosition { paragraph: FIRST, byte: 0 },
            jueony_editor_native::note_editing::BodyNoteKind::Footnote).unwrap().version
    } else {
        split.version
    };
    let bytes = source.encode_document(version, DocumentFormat::Hwpx).unwrap();
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            assert_eq!(xml.matches("ROWFIRST").count(), 1);
            assert_eq!(xml.matches("ROWSECOND").count(), 1);
            let second = if ragged { "\t둘째" } else { ROWS[1] };
            let patched = xml.replace("ROWFIRST", &ROWS[0].replace('\t', TAB))
                .replace("ROWSECOND", &second.replace('\t', TAB));
            output.write_all(patched.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn select_rows(window: &Window, second: &str) {
    let mut preview = window.state.preview.borrow_mut();
    preview.return_from_story(TextPosition { paragraph: FIRST, byte: 0 });
    for _ in 0..ROWS[0].chars().count() + 1 + second.chars().count() {
        preview.move_horizontal(crate::selection::Direction::Right, true);
    }
}

#[test]
fn native_tabular_text_conversion_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("native_tabular_text_conversion_roundtrips_both_formats", || {
        let window = Window::create().unwrap();
        let state = &window.state;
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let mut source = jueony_editor_native::open();
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let base = fixture(&mut source, false, false);
            let version = source.open_document(&base).unwrap();
            let bytes = source.encode_document(version, format).unwrap();
            let file = scratch.path().join(format!("work.{extension}"));
            std::fs::write(&file, &bytes).unwrap();
            state.open_document_path(window.hwnd, file.clone());
            let before = state.preview.borrow().page_with_version().unwrap().0;
            let original = source.open_document(&bytes).unwrap();
            for (paragraph, text) in [FIRST, SECOND].into_iter().zip(ROWS) {
                assert_eq!(source.paragraph(original, paragraph).unwrap(), text);
            }
            assert_eq!(source.paragraph(original, NEIGHBOR).unwrap(), "이웃 그대로");
            select_rows(&window, ROWS[1]);
            command(&window, MenuCommand::ConvertTabularText);
            assert_eq!(state.preview.borrow().notice(), Some("선택한 문자열을 표로 바꿨습니다."));
            let after = state.preview.borrow().page_with_version().unwrap().0;
            assert_eq!(after.revision, before.revision + 1);
            assert_eq!(std::fs::read(&file).unwrap(), bytes);
            command(&window, MenuCommand::Save);
            let reopened = source.open_file(file.clone()).unwrap();
            let tables = source.tables(reopened, FIRST).unwrap();
            assert_eq!(tables.len(), 1);
            for (row, values) in ROWS.into_iter().enumerate() {
                for (column, expected) in values.split('\t').enumerate() {
                    let at = CellParagraph { table: tables[0], row: row as u16, column: column as u16, paragraph: 0 };
                    assert_eq!(source.cell_paragraph(reopened, at).unwrap(), expected);
                }
            }
            assert_eq!(source.paragraph(reopened, FIRST).unwrap(), "");
            assert_eq!(source.paragraph(reopened, SECOND).unwrap(), "");
            assert_eq!(source.paragraph(reopened, NEIGHBOR).unwrap(), "이웃 그대로");
            command(&window, MenuCommand::Undo);
            let undone = state.preview.borrow().page_with_version().unwrap().0;
            command(&window, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(undone));
            command(&window, MenuCommand::Save);
            let reopened = source.open_file(file).unwrap();
            assert!(source.tables(reopened, FIRST).unwrap().is_empty());
            assert_eq!(source.paragraph(reopened, FIRST).unwrap(), ROWS[0]);
            assert_eq!(source.paragraph(reopened, SECOND).unwrap(), ROWS[1]);
            assert_eq!(source.paragraph(reopened, NEIGHBOR).unwrap(), "이웃 그대로");

            for (name, ragged, with_note, row) in [
                ("ragged", true, false, Some("\t둘째")),
                ("protected", false, true, Some(ROWS[1])),
                ("partial", false, false, None),
            ] {
                let variant = fixture(&mut source, ragged, with_note);
                let version = source.open_document(&variant).unwrap();
                let bytes = source.encode_document(version, format).unwrap();
                assert_rejected(&window, &scratch.path().join(format!("{name}.{extension}")), &bytes, row);
            }
        }
    });
}

fn command(window: &Window, menu: MenuCommand) {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None); }
}

#[test]
fn native_table_to_text_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("native_table_to_text_roundtrips_both_formats", || {
        let window = Window::create().unwrap();
        let state = &window.state;
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = fixture(&mut editor, false, false);
        let version = editor.open_document(&seed).unwrap();
        let converted = editor.convert_tabular_text(version, TextPosition { paragraph: FIRST, byte: 0 },
            TextPosition { paragraph: SECOND, byte: ROWS[1].len() }).unwrap().version;
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let bytes = editor.encode_document(converted, format).unwrap();
            let mut guard = jueony_editor_native::open();
            let file = scratch.path().join(format!("table.{ext}"));
            std::fs::write(&file, &bytes).unwrap();
            let clean = guard.open_file(file.clone()).unwrap();
            let table = guard.tables(clean, FIRST).unwrap()[0];
            let wrong = jueony_editor_native::TableAddress { control: table.control + 1, ..table };
            assert_eq!(guard.convert_table_to_text(clean, wrong), Err(jueony_editor_native::DocumentError::InvalidRange));
            assert_eq!(guard.tables(clean, FIRST).unwrap(), [table]);
            assert!(std::fs::read(&file).unwrap() == bytes);
            let merged = guard.edit_table_span(clean, table, jueony_editor_native::TableSpanEdit::Merge {
                start: (0, 0), end: (0, 1),
            }).unwrap();
            let merged_bytes = guard.encode_document(merged, format).unwrap();
            let merged_file = scratch.path().join(format!("merged.{ext}"));
            std::fs::write(&merged_file, &merged_bytes).unwrap();
            let merged = guard.open_file(merged_file.clone()).unwrap();
            let owner = guard.tables(merged, FIRST).unwrap()[0];
            let layout = guard.page_layout(merged, 0..1).unwrap();
            assert_eq!(guard.convert_table_to_text(merged, owner), Err(jueony_editor_native::DocumentError::Unsupported));
            assert_eq!(guard.page_layout(merged, 0..1).unwrap(), layout);
            assert!(std::fs::read(&merged_file).unwrap() == merged_bytes);
            state.open_document_path(window.hwnd, file.clone());
            let before = state.preview.borrow().page_with_version().unwrap().0;
            command(&window, MenuCommand::ConvertTableToText);
            assert!(state.preview.borrow().is_current_version(before));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            command(&window, MenuCommand::ConvertTableToText);
            assert_eq!(state.preview.borrow().notice(), Some("선택한 표를 탭 구분 문자열로 바꿨습니다."), "{ext}");
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, before.revision + 1);
            assert_eq!(std::fs::read(&file).unwrap(), bytes);
            command(&window, MenuCommand::Save);
            let mut reopened = jueony_editor_native::open();
            let saved = reopened.open_file(file.clone()).unwrap();
            assert!(reopened.tables(saved, FIRST).unwrap().is_empty());
            assert_eq!(reopened.paragraph(saved, FIRST).unwrap(), ROWS[0]);
            assert_eq!(reopened.paragraph(saved, SECOND).unwrap(), ROWS[1]);
            let trailing = Paragraph { section: 0, index: 3 };
            assert_eq!(reopened.paragraph(saved, NEIGHBOR).unwrap(), "");
            assert_eq!(reopened.paragraph(saved, trailing).unwrap(), "이웃 그대로");
            command(&window, MenuCommand::Undo);
            let undone = state.preview.borrow().page_with_version().unwrap().0;
            command(&window, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(undone));
            command(&window, MenuCommand::Save);
            let saved = reopened.open_file(file).unwrap();
            let table = reopened.tables(saved, FIRST).unwrap()[0];
            for (row, values) in ROWS.into_iter().enumerate() {
                for (column, value) in values.split('\t').enumerate() {
                    let cell = CellParagraph { table, row: row as u16, column: column as u16, paragraph: 0 };
                    assert_eq!(reopened.cell_paragraph(saved, cell).unwrap(), value);
                }
            }
            assert_eq!(reopened.paragraph(saved, NEIGHBOR).unwrap(), "이웃 그대로");
        }
    });
}

fn assert_rejected(window: &Window, file: &std::path::Path, bytes: &[u8], second: Option<&str>) {
    std::fs::write(file, bytes).unwrap();
    let state = &window.state;
    state.open_document_path(window.hwnd, file.to_owned());
    if let Some(second) = second {
        select_rows(window, second);
    } else {
        state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Right, true);
    }
    let before = state.preview.borrow().page_with_version().unwrap().0;
    command(window, MenuCommand::ConvertTabularText);
    assert_eq!(state.preview.borrow().notice(), Some("한 쪽 본문의 완전한 문단에서 열 수가 같은 탭 구분 문자열을 선택하세요."));
    command(window, MenuCommand::Undo);
    assert!(state.preview.borrow().is_current_version(before));
    assert_eq!(std::fs::read(file).unwrap(), bytes);
}

#[test]
fn native_explicit_delimiters_roundtrip_both_formats() {
    window_tabs_test::on_worker_desktop("native_explicit_delimiters_roundtrip_both_formats", || {
        use jueony_editor_native::{CellTextRange, DocumentError, ReplaceCellText, TableDelimiter};
        let window = Window::create().unwrap();
        let state = &window.state;
        unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            for (symbol, delimiter, to_text, to_table) in [
                (",", TableDelimiter::Comma, MenuCommand::ConvertTableToCommaText, MenuCommand::ConvertCommaTextToTable),
                (";", TableDelimiter::Semicolon, MenuCommand::ConvertTableToSemicolonText, MenuCommand::ConvertSemicolonTextToTable),
            ] {
                let mut editor = jueony_editor_native::open();
                let seed = fixture(&mut editor, false, false);
                let version = editor.open_document(&seed).unwrap();
                let end = TextPosition { paragraph: SECOND, byte: ROWS[1].len() };
                let table_version = editor.convert_tabular_text(version, TextPosition { paragraph: FIRST, byte: 0 }, end).unwrap().version;
                let bytes = editor.encode_document(table_version, format).unwrap();
                for literal in [symbol, "\"인용\""] {
                    let table_version = editor.open_document(&bytes).unwrap();
                    let table = editor.tables(table_version, FIRST).unwrap()[0];
                    let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
                    let bad = editor.replace_cell_text(ReplaceCellText {
                        version: table_version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: literal,
                    }).unwrap().version;
                    assert_eq!(editor.convert_table_to_delimited_text(bad, table, delimiter), Err(DocumentError::Unsupported));
                    assert_eq!(editor.cell_paragraph(bad, cell).unwrap(), literal);
                    let undone = editor.undo(bad).unwrap();
                    assert_eq!(editor.cell_paragraph(undone, cell).unwrap(), "");
                }
                let file = scratch.path().join(format!("{delimiter:?}-table.{ext}"));
                std::fs::write(&file, &bytes).unwrap();
                state.open_document_path(window.hwnd, file.clone());
                let initial = state.preview.borrow().page_with_version().unwrap().0;
                window_tabs_test::click_table_cell(&window, 0, 0, false);
                command(&window, to_text);
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, initial.revision + 1);
                assert!(std::fs::read(&file).unwrap() == bytes);
                command(&window, MenuCommand::Save);
                let version = editor.open_file(file.clone()).unwrap();
                let rows = ROWS.map(|row| row.replace('\t', symbol));
                assert_eq!(editor.paragraph(version, FIRST).unwrap(), rows[0]);
                assert_eq!(editor.paragraph(version, SECOND).unwrap(), rows[1]);
                let text_bytes = std::fs::read(&file).unwrap();
                command(&window, MenuCommand::Undo);
                let undone = state.preview.borrow().page_with_version().unwrap().0;
                command(&window, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(undone));
                command(&window, MenuCommand::Save);
                let restored = editor.open_file(file).unwrap();
                assert_eq!(editor.tables(restored, FIRST).unwrap().len(), 1);

                let text_file = scratch.path().join(format!("{delimiter:?}-text.{ext}"));
                std::fs::write(&text_file, &text_bytes).unwrap();
                state.open_document_path(window.hwnd, text_file.clone());
                let initial = state.preview.borrow().page_with_version().unwrap().0;
                select_rows(&window, &rows[1]);
                command(&window, to_table);
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, initial.revision + 1);
                assert!(std::fs::read(&text_file).unwrap() == text_bytes);
                command(&window, MenuCommand::Save);
                let version = editor.open_file(text_file.clone()).unwrap();
                let table = editor.tables(version, FIRST).unwrap()[0];
                for (row, value) in ROWS.into_iter().enumerate() {
                    for (column, expected) in value.split('\t').enumerate() {
                        let cell = CellParagraph { table, row: row as u16, column: column as u16, paragraph: 0 };
                        assert_eq!(editor.cell_paragraph(version, cell).unwrap(), expected);
                    }
                }
                command(&window, MenuCommand::Undo);
                let undone = state.preview.borrow().page_with_version().unwrap().0;
                command(&window, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(undone));
                command(&window, MenuCommand::Save);
                let version = editor.open_file(text_file).unwrap();
                assert_eq!(editor.paragraph(version, FIRST).unwrap(), rows[0]);
                assert_eq!(editor.paragraph(version, SECOND).unwrap(), rows[1]);
                let quoted = editor.replace_text(ReplaceText {
                    version, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: "\"",
                }).unwrap();
                assert_eq!(editor.convert_delimited_text(quoted, TextPosition { paragraph: FIRST, byte: 0 }, end, delimiter),
                    Err(DocumentError::Unsupported));
            }
        }
    });
}
