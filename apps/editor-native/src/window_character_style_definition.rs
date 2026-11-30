//! N012: editing a named character style's definition from the format menu.
//!
//! The style's stored link decides what the edit can reach. An owned record moves
//! every linked body and table-cell range to the new definition in one undo step.
//! A record shared with another style is first given a record of its own, as a
//! separate undo step, after the user agrees; text already using the shared record
//! keeps its look because its origin cannot be proved.

use jueony_editor_native::{
    CharacterStyleDefinitionChange, CharacterStyleLink, CharacterStyleOwnership, DocumentError, DocumentVersion,
    FontSlant, FontWeight,
};

use super::{HWND, WindowState, style_menu_position};
use crate::window::window_paragraph_tabs::FormattingTarget;

pub(super) const DEDICATE_TITLE: &str = "글자 스타일 정의 분리";
pub(super) const CONFIRM_TITLE: &str = "글자 스타일 정의 변경 확인";
pub(super) const SIZE_TITLE: &str = "글자 스타일 크기";
pub(super) const COLOR_TITLE: &str = "글자 스타일 글자색";
const STALE: &str = "문서, 선택 또는 글자 스타일이 바뀌었습니다. 다시 선택하세요.";

/// The rows of the property list, in order. Ids start at 1 so 0 never means a choice.
pub(super) const CHANGES: [(u16, &str); 10] = [
    (1, "굵게"), (2, "굵게 해제"), (3, "기울임"), (4, "기울임 해제"), (5, "밑줄"), (6, "밑줄 해제"),
    (7, "취소선"), (8, "취소선 해제"), (9, "글자 크기 지정…"), (10, "글자색 지정…"),
];

struct DefinitionPlan {
    version: DocumentVersion,
    style: u8,
    name: String,
    link: CharacterStyleLink,
    change: CharacterStyleDefinitionChange,
    label: String,
}

fn show_question(hwnd: HWND, title: &str, text: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW};
    use windows::core::PCWSTR;
    let text: Vec<_> = text.encode_utf16().chain([0]).collect();
    let title: Vec<_> = title.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(hwnd), PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_YESNO | MB_DEFBUTTON2) == IDYES }
}

/// Parses a size in points with at most two decimals into hundredths of a point.
pub(super) fn parse_point_size(input: &str) -> Option<i32> {
    let value: f64 = input.trim().strip_suffix("pt").unwrap_or(input.trim()).trim().parse().ok()?;
    let hundredths = (value * 100.0).round();
    ((value * 100.0 - hundredths).abs() < 1e-6 && (100.0..=20000.0).contains(&hundredths))
        .then_some(hundredths as i32)
}

/// Parses `#RRGGBB`.
pub(super) fn parse_rgb(input: &str) -> Option<[u8; 3]> {
    let hex = input.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

fn link_summary(link: &CharacterStyleLink) -> String {
    let cells = link.linked.iter().filter(|range| range.in_table).count();
    let mut samples: Vec<String> = link.linked.iter().take(3).map(|range| {
        let mut text: String = range.text.chars().take(20).collect();
        if range.text.chars().count() > 20 { text.push('…'); }
        format!("\"{text}\"")
    }).collect();
    if link.linked.len() > 3 { samples.push("…".into()); }
    let mut summary = format!(
        "연결된 글자: {}곳 (본문 {}곳, 표 셀 {}곳)", link.linked.len(), link.linked.len() - cells, cells,
    );
    if !samples.is_empty() {
        summary.push_str(&format!("\n예: {}", samples.join(", ")));
    }
    summary
}

impl WindowState {
    pub(in crate::window) fn edit_character_style_definition(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let styles = match self.preview.borrow().stored_character_styles() {
            Ok(styles) if !styles.is_empty() => styles,
            Ok(_) => return self.set_notice(hwnd, "정의를 바꿀 글자 스타일이 없습니다."),
            Err(_) => return self.set_notice(hwnd, "문서의 글자 스타일을 확인할 수 없습니다."),
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let chosen = (|| {
            let point = style_menu_position()?;
            crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &styles, None)
                .map_err(|_| "글자 스타일 목록을 열 수 없습니다.")
        })();
        self.file_prompt.set(false);
        let style = match chosen {
            Ok(Some(style)) => style,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let name = styles.iter().find(|(id, _)| *id == style).map(|(_, name)| name.clone()).unwrap_or_default();
        let Some(scope) = self.owned_character_style_scope(hwnd, scope, style, &name) else { return };
        self.file_prompt.set(true);
        let plan = self.choose_character_definition_change(hwnd, &scope, style, name);
        self.file_prompt.set(false);
        let plan = match plan {
            Ok(Some(plan)) => plan,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        self.run_formatting_edit(hwnd, scope, |preview| {
            let result = preview.set_character_style_definition(plan.version, plan.style, plan.link.definition, plan.change);
            match result {
                Ok(edit) if edit.changed => preview.show_notice(&format!(
                    "'{}' 정의를 바꾸고({}) 연결된 글자 {}곳에 적용했습니다.", plan.name, plan.label, edit.ranges,
                )),
                Ok(_) => preview.show_notice("글자 스타일에 이미 같은 정의가 지정되어 있습니다."),
                Err(DocumentError::StaleVersion) => preview.show_notice(STALE),
                Err(DocumentError::Unsupported) => preview.show_notice(
                    "공유 정의 또는 바꿀 수 없는 곳의 참조가 있어 글자 스타일 정의를 바꾸지 않았습니다.",
                ),
                Err(_) => preview.show_notice("글자 스타일 정의를 바꿀 수 없습니다."),
            }
        });
    }

    /// Returns a formatting target whose style owns its record. A style shared with
    /// other styles is first given its own record, as a separate undo step, after the
    /// user agrees. Numbering and bullet references cannot be separated here.
    fn owned_character_style_scope(
        &self, hwnd: HWND, scope: FormattingTarget, style: u8, name: &str,
    ) -> Option<FormattingTarget> {
        let link = self.preview.borrow().character_style_link(style);
        let (version, link) = match link {
            Ok(link) => link,
            Err(_) => {
                self.set_notice(hwnd, "글자 스타일의 저장 연결을 확인할 수 없습니다.");
                return None;
            }
        };
        let others = match &link.ownership {
            CharacterStyleOwnership::Owned => return Some(scope),
            CharacterStyleOwnership::ReferencedByResources => {
                self.set_notice(hwnd, "문단 번호나 글머리표가 같은 글자 모양을 사용해 이 스타일의 정의를 바꿀 수 없습니다.");
                return None;
            }
            CharacterStyleOwnership::SharedWithStyles(others) => others.clone(),
        };
        let declarations = self.preview.borrow().stored_body_styles().map(|(_, styles)| styles).unwrap_or_default();
        let characters = self.preview.borrow().stored_character_styles().unwrap_or_default();
        let shared: Vec<String> = others.iter().map(|id| {
            declarations.iter().chain(&characters).find(|(candidate, _)| candidate == id)
                .map_or_else(|| format!("[{id}]"), |(_, label)| format!("[{id}] {label}"))
        }).collect();
        let question = format!(
            "글자 스타일: [{style}] {name}\n저장 모양 ID {}를 다른 스타일도 선언합니다: {}\n\n이 스타일에 별도 모양을 만들어야 정의를 바꿀 수 있습니다.\n이미 이 모양을 쓰는 글자는 출처를 구분할 수 없어 지금 모양을 그대로 유지합니다.\n분리한 뒤 이 스타일을 다시 적용한 글자부터 정의 변경이 반영됩니다.\n\n별도 모양을 만들까요? (되돌리기 한 단계)",
            link.shape, shared.join(", "),
        );
        self.file_prompt.set(true);
        let accepted = show_question(hwnd, DEDICATE_TITLE, &question);
        self.file_prompt.set(false);
        if !accepted || self.tsf_is_composing() {
            return None;
        }
        let mut dedicated = false;
        self.run_formatting_edit(hwnd, scope, |preview| match preview.dedicate_character_style(version, style, link.definition) {
            Ok(()) => {
                dedicated = true;
                preview.show_notice("글자 스타일에 별도 모양을 만들었습니다.");
            }
            Err(DocumentError::StaleVersion) => preview.show_notice(STALE),
            Err(_) => preview.show_notice("글자 스타일에 별도 모양을 만들 수 없습니다."),
        });
        if !dedicated || !self.drain_tsf(hwnd, false) {
            return None;
        }
        // The revision changed; the definition edit is checked against the new one.
        self.capture_formatting_target(hwnd)
    }

    fn choose_character_definition_change(
        &self, hwnd: HWND, scope: &FormattingTarget, style: u8, name: String,
    ) -> Result<Option<DefinitionPlan>, &'static str> {
        let (version, link) = self.preview.borrow().character_style_link(style)
            .map_err(|_| "글자 스타일의 저장 연결을 확인할 수 없습니다.")?;
        if link.ownership != CharacterStyleOwnership::Owned {
            return Err("다른 스타일과 공유하는 정의는 바꿀 수 없습니다.");
        }
        if link.other_references > 0 {
            return Err("머리말·각주·글상자 등 정의 변경이 닿지 않는 곳에 연결된 글자가 있어 정의를 바꿀 수 없습니다.");
        }
        let point = style_menu_position()?;
        let rows: Vec<(u16, String)> = CHANGES.iter().map(|(id, label)| (*id, (*label).to_owned())).collect();
        let Some(choice) = crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &rows, None)
            .map_err(|_| "정의 항목 목록을 열 수 없습니다.")? else { return Ok(None) };
        let mut change = CharacterStyleDefinitionChange::default();
        let label = match choice {
            1 | 2 => {
                change.weight = Some(if choice == 1 { FontWeight::Bold } else { FontWeight::Regular });
                CHANGES[usize::from(choice - 1)].1.to_owned()
            }
            3 | 4 => {
                change.slant = Some(if choice == 3 { FontSlant::Italic } else { FontSlant::Upright });
                CHANGES[usize::from(choice - 1)].1.to_owned()
            }
            5 | 6 => {
                change.underline = Some(choice == 5);
                CHANGES[usize::from(choice - 1)].1.to_owned()
            }
            7 | 8 => {
                change.strikethrough = Some(choice == 7);
                CHANGES[usize::from(choice - 1)].1.to_owned()
            }
            9 => {
                let Some(input) = crate::story_dialog::edit_single_line(
                    hwnd, SIZE_TITLE, "1~200pt, 소수 둘째 자리까지", "10",
                ).map_err(|_| "글자 크기 입력 창을 열 수 없습니다.")? else { return Ok(None) };
                let size = parse_point_size(&input).ok_or("1~200pt 사이의 크기를 소수 둘째 자리까지 입력하세요.")?;
                change.size = Some(size);
                format!("글자 크기 {}pt", f64::from(size) / 100.0)
            }
            10 => {
                let Some(input) = crate::story_dialog::edit_single_line(
                    hwnd, COLOR_TITLE, "#RRGGBB 형식의 글자색", "#000000",
                ).map_err(|_| "글자색 입력 창을 열 수 없습니다.")? else { return Ok(None) };
                let color = parse_rgb(&input).ok_or("#RRGGBB 형식의 글자색을 입력하세요.")?;
                change.text_color = Some(color);
                format!("글자색 #{:02X}{:02X}{:02X}", color[0], color[1], color[2])
            }
            _ => return Err("선택한 정의 항목을 확인할 수 없습니다."),
        };
        let question = format!(
            "글자 스타일: [{style}] {name}\n저장 모양 ID {} · 이 스타일만 사용\n바꿀 정의: {label}\n{}\n\n같은 모양의 직접 서식과 다른 스타일은 바뀌지 않습니다.\n적용할까요? (되돌리기 한 단계)",
            link.shape, link_summary(&link),
        );
        if !show_question(hwnd, CONFIRM_TITLE, &question) {
            return Ok(None);
        }
        if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), scope) {
            return Err(STALE);
        }
        Ok(Some(DefinitionPlan { version, style, name, link, change, label }))
    }
}

#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn n012_definition_size_and_color_inputs_are_parsed_exactly() {
        assert_eq!(parse_point_size("10"), Some(1000));
        assert_eq!(parse_point_size(" 10.5pt "), Some(1050));
        assert_eq!(parse_point_size("1"), Some(100));
        assert_eq!(parse_point_size("200"), Some(20000));
        for rejected in ["0.99", "200.01", "10.555", "abc", "", "-3"] {
            assert_eq!(parse_point_size(rejected), None, "{rejected}");
        }
        assert_eq!(parse_rgb("#1A2b3C"), Some([0x1a, 0x2b, 0x3c]));
        for rejected in ["1A2B3C", "#1A2B3", "#1A2B3CD", "#GG0000", "#가나다"] {
            assert_eq!(parse_rgb(rejected), None, "{rejected}");
        }
        assert_eq!(CHANGES.iter().map(|(id, _)| *id).collect::<Vec<_>>(), (1..=10).collect::<Vec<u16>>());
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_character_style_definition_test.rs"]
mod tests;
