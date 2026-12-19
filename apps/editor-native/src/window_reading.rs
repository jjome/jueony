//! 파일 › 점자로 바꾸기 (문서 전체, 선택 글자, 설정) and 파일 › DAISY 문서 (DAISY로 저장하기, DAISY 스타일
//! 가져오기).

use super::*;

use crate::braille::{self, BrailleSettings};
use crate::daisy::{self, DaisySettings, DaisyStamp};
use crate::file_dialog::exchange_files::{ExchangeFile, save_exchange_file};
use crate::reading_dialogs::{self as dialogs, BrailleOutput};

const BRAILLE_FILE: &str = "braille-settings.json";
const DAISY_FILE: &str = "daisy-settings.json";

fn stored(name: &str) -> serde_json::Value {
    crate::phrases::named_file(name).and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn store(name: &str, value: &serde_json::Value) {
    if let Some(path) = crate::phrases::named_file(name) {
        let _ = std::fs::write(path, value.to_string());
    }
}

/// The last 점자로 바꾸기 설정, or the defaults.
fn braille_settings() -> (BrailleSettings, BrailleOutput) {
    let kept = stored(BRAILLE_FILE);
    let count = |key: &str, range: std::ops::RangeInclusive<usize>, default: usize| {
        kept[key].as_u64().and_then(|count| usize::try_from(count).ok()).filter(|count| range.contains(count)).unwrap_or(default)
    };
    let usual = BrailleSettings::default();
    let settings = BrailleSettings {
        cells: count("cells", BrailleSettings::CELLS, usual.cells),
        lines: count("lines", BrailleSettings::LINES, usual.lines),
        page_numbers: kept["pageNumbers"].as_bool().unwrap_or(usual.page_numbers),
        contracted: kept["contracted"].as_bool().unwrap_or(usual.contracted),
    };
    let output = kept["output"].as_u64().and_then(|index| BrailleOutput::ALL.get(index as usize).copied()).unwrap_or_default();
    (settings, output)
}

/// A title as a file name a DAISY player reads anywhere: ASCII letters, digits, `-` and `_`.
fn ascii_name(name: &str) -> String {
    let name: String = name.chars().filter(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_')).take(40).collect();
    if name.is_empty() { "book".to_owned() } else { name }
}

impl WindowState {
    /// 점자로 바꾸기 › 설정.
    pub(super) fn open_braille_settings(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        let (settings, output) = braille_settings();
        let Some((settings, output)) = self.with_dialog(hwnd, || dialogs::braille(hwnd, settings, output)) else { return };
        store(BRAILLE_FILE, &serde_json::json!({
            "cells": settings.cells, "lines": settings.lines, "pageNumbers": settings.page_numbers, "contracted": settings.contracted,
            "output": BrailleOutput::ALL.iter().position(|known| *known == output).unwrap_or(0),
        }));
        self.set_notice(hwnd, "점자로 바꾸기 설정을 저장했습니다.");
    }

    /// 점자로 바꾸기 › 문서 전체 and 선택 글자, with the last settings.
    pub(super) fn convert_to_braille(&self, hwnd: HWND, selection: bool) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        let (settings, output) = braille_settings();
        let mut unknown = 0;
        let paragraphs = if selection {
            let Some(text) = self.preview.borrow().selected_plain_text() else {
                return self.set_notice(hwnd, "점자로 바꿀 글자를 블록으로 고르세요.");
            };
            braille::plain_text(&text, settings.contracted, &mut unknown)
        } else {
            let Ok(content) = self.preview.borrow().reading_content() else {
                return self.set_notice(hwnd, "문서 내용을 읽을 수 없습니다.");
            };
            braille::document(&content, settings.contracted, &mut unknown)
        };
        if paragraphs.iter().all(|paragraph| paragraph.words.is_empty()) {
            return self.set_notice(hwnd, "점자로 바꿀 글자가 없습니다.");
        }
        let pages = braille::pages(&paragraphs, settings);
        let left = if unknown > 0 { format!(" 점자 표기가 없는 기호 {unknown}개는 ⠿로 적었습니다.") } else { String::new() };
        let done = match output {
            BrailleOutput::Document => {
                let Ok(defaults) = self.new_document_defaults() else {
                    return self.set_notice(hwnd, "새 문서 기본값을 읽을 수 없습니다.");
                };
                let text = braille::unicode_text(&pages).replace("\r\n", "\n");
                let Ok(preview) = Preview::new_body_draft(defaults, text.trim_end_matches('\n')) else {
                    return show_file_error(hwnd, "점자를 새 문서로 만들 수 없습니다.");
                };
                if self.tab_change_blocked(hwnd) || !self.publish_document_tab(hwnd, preview) {
                    return;
                }
                format!("{}쪽의 점자를 새 문서로 만들었습니다.{left}", pages.len())
            }
            BrailleOutput::Brf | BrailleOutput::Text => {
                let kind = if output == BrailleOutput::Brf { ExchangeFile::Brf } else { ExchangeFile::BrailleText };
                if !self.plain_copy_allowed(hwnd) {
                    return;
                }
                let path = match self.with_dialog(hwnd, || save_exchange_file(hwnd, kind)) {
                    Ok(Some(path)) => path,
                    Ok(None) => return,
                    Err(error) => return show_file_error(hwnd, &error.to_string()),
                };
                let bytes = match output {
                    BrailleOutput::Brf => braille::braille_ascii(&pages),
                    _ => [b"\xEF\xBB\xBF".as_slice(), braille::unicode_text(&pages).as_bytes()].concat(),
                };
                if std::fs::write(&path, bytes).is_err() {
                    return show_file_error(hwnd, "점자 파일을 저장할 수 없습니다.");
                }
                format!("{}쪽의 점자를 {}에 저장했습니다.{left}", pages.len(), path.display())
            }
        };
        self.set_notice(hwnd, done);
    }

    /// DAISY로 저장하기: the settings, then a new folder that holds the book.
    pub(super) fn save_daisy(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) || !self.plain_copy_allowed(hwnd) {
            return;
        }
        let Ok(content) = self.preview.borrow().reading_content() else {
            return self.set_notice(hwnd, "문서 내용을 읽을 수 없습니다.");
        };
        let kept = stored(DAISY_FILE);
        let text = |key: &str| kept[key].as_str().unwrap_or_default().to_owned();
        let flag = |key: &str| kept[key].as_bool().unwrap_or(true);
        let (summary, file) = {
            let preview = self.preview.borrow();
            let summary = preview.document_summary().map(|(values, _)| values).unwrap_or_default();
            (summary, preview.file_path().and_then(Path::file_stem).map(|name| name.to_string_lossy().into_owned()))
        };
        let given = |value: &str| Some(value.trim().to_owned()).filter(|value| !value.is_empty());
        let settings = DaisySettings {
            title: daisy::styled_text(&content, "doctitle").or_else(|| given(&summary[0])).or(file).unwrap_or_else(|| "제목 없음".to_owned()),
            author: daisy::styled_text(&content, "docauthor").or_else(|| given(&summary[2])).unwrap_or_default(),
            publisher: text("publisher"),
            language: given(&text("language")).unwrap_or_else(|| "ko".to_owned()),
            pages: flag("pages"),
            pictures: flag("pictures"),
            notes: flag("notes"),
            depth: kept["depth"].as_u64().and_then(|depth| u8::try_from(depth).ok()).filter(|depth| (1..=6).contains(depth)).unwrap_or(6),
        };
        let Some(settings) = self.with_dialog(hwnd, || dialogs::daisy(hwnd, &settings)) else { return };
        store(DAISY_FILE, &serde_json::json!({
            "publisher": settings.publisher, "language": settings.language, "pages": settings.pages, "pictures": settings.pictures,
            "notes": settings.notes, "depth": settings.depth,
        }));
        let path = match self.with_dialog(hwnd, || save_exchange_file(hwnd, ExchangeFile::Daisy)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let pages = if settings.pages { self.preview.borrow().reading_pages() } else { Vec::new() };
        let uid = match unsafe { windows::Win32::System::Com::CoCreateGuid() } {
            Ok(id) => format!("urn:uuid:{id:?}").to_ascii_lowercase(),
            Err(_) => return show_file_error(hwnd, "책의 고유 번호를 만들 수 없습니다."),
        };
        let stamp = DaisyStamp {
            uid,
            date: super::window_calendar_stamp::today_iso(),
            name: ascii_name(&path.file_stem().unwrap_or_default().to_string_lossy()),
        };
        let book = daisy::build(&content, pages, &settings, &stamp);
        // The book is several files, so it goes into a folder of the chosen name.
        let folder = path.with_extension("");
        match daisy::write(&book, &folder) {
            Ok(()) => {
                let mut done = format!("{} 폴더에 DAISY 도서를 저장했습니다.", folder.display());
                if book.left_out > 0 {
                    done.push_str(&format!(" JPEG나 PNG가 아닌 그림 {}개는 설명만 넣었습니다.", book.left_out));
                }
                if book.undescribed > 0 {
                    done.push_str(&format!(" 설명문이 없는 그림이 {}개 있습니다.", book.undescribed));
                }
                self.set_notice(hwnd, done);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                show_file_error(hwnd, &format!("{} 폴더가 이미 있습니다. 다른 이름을 고르세요.", folder.display()));
            }
            Err(_) => show_file_error(hwnd, "DAISY 도서를 저장할 수 없습니다."),
        }
    }

    /// DAISY 스타일 가져오기: adds the styles that stand for DTBook's elements.
    pub(super) fn import_daisy_styles(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서에는 스타일을 가져올 수 없습니다.");
        }
        let added = self.preview.borrow_mut().add_reading_styles(&daisy::styles());
        match added {
            Ok(0) => self.set_notice(hwnd, "DAISY 스타일이 이미 모두 있습니다."),
            Ok(count) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, format!("DAISY 스타일 {count}개를 가져왔습니다. 스타일에서 골라 문단에 적용하세요."));
            }
            Err(_) => self.set_notice(hwnd, "이 문서에는 DAISY 스타일을 더할 수 없습니다."),
        }
    }
}
