//! N012: editing a named character style's definition from the format menu.
//!
//! The style's stored link decides what the edit can reach. An owned record moves
//! every linked range, in every story, to the new definition in one undo step.
//! A record shared with another style is first given a record of its own, as a
//! separate undo step, after the user agrees. The file cannot say which existing
//! text came from which style, so the user picks the ranges that move with it;
//! the rest keeps the shared record and its look. A record that numbering heads
//! or bullets also draw with holds only this style's text, so separating it moves
//! all of that text and leaves the heads on the previous record.

use jueony_editor_native::{
    CharacterStyleDefinitionChange, CharacterStyleLink, CharacterStyleLinkedRange, CharacterStyleOwnership,
    CharacterStyleStory, DocumentError, DocumentVersion, FontSlant, FontWeight,
};

use super::{HWND, WindowState, style_menu_position};
use crate::window::window_paragraph_tabs::FormattingTarget;

pub(super) const DEDICATE_TITLE: &str = "글자 스타일 정의 분리";
pub(super) const RESOURCES_TITLE: &str = "글자 스타일과 번호 머리 분리";
pub(super) const CONFIRM_TITLE: &str = "글자 스타일 정의 변경 확인";
/// The pick list shows at most this many existing ranges.
pub(super) const PICK_LIMIT: usize = 30;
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

/// Where a linked range sits, as the confirmation and the pick list name it.
pub(super) fn story_label(range: &CharacterStyleLinkedRange) -> String {
    let story = match range.story {
        CharacterStyleStory::Body => "본문",
        CharacterStyleStory::Header => "머리말",
        CharacterStyleStory::Footer => "꼬리말",
        CharacterStyleStory::Footnote => "각주",
        CharacterStyleStory::Endnote => "미주",
        CharacterStyleStory::Memo => "숨은 설명·메모",
        CharacterStyleStory::TextBox => "글상자",
        CharacterStyleStory::Caption => "캡션",
        CharacterStyleStory::MasterPage => "바탕쪽",
    };
    if range.in_table { format!("{story} 표 셀") } else { story.to_owned() }
}

fn quoted(text: &str) -> String {
    let mut shown: String = text.chars().take(20).map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    if text.chars().count() > 20 { shown.push('…'); }
    format!("\"{shown}\"")
}

/// One row of the pick list: a check mark, the story, the paragraph and the text.
pub(super) fn pick_label(range: &CharacterStyleLinkedRange, picked: bool) -> String {
    if range.story == CharacterStyleStory::MasterPage {
        return format!("－ {} · {} (옮길 수 없음)", story_label(range), quoted(&range.text));
    }
    format!(
        "{} {} · {}구역 {}문단 · {}", if picked { "☑" } else { "☐" }, story_label(range),
        range.anchor.section + 1, range.anchor.index + 1, quoted(&range.text),
    )
}

/// The linked text in every story, counted by story, with three samples.
pub(super) fn link_summary(link: &CharacterStyleLink) -> String {
    let mut stories: Vec<(String, usize)> = Vec::new();
    for range in &link.linked {
        let label = story_label(range);
        match stories.iter_mut().find(|(known, _)| *known == label) {
            Some((_, count)) => *count += 1,
            None => stories.push((label, 1)),
        }
    }
    let mut summary = format!("연결된 글자: {}곳", link.linked.len());
    if !stories.is_empty() {
        let parts: Vec<String> = stories.iter().map(|(label, count)| format!("{label} {count}곳")).collect();
        summary.push_str(&format!(" ({})", parts.join(", ")));
    }
    let mut samples: Vec<String> = link.linked.iter().take(3).map(|range| quoted(&range.text)).collect();
    if link.linked.len() > 3 { samples.push("…".into()); }
    if !samples.is_empty() {
        summary.push_str(&format!("\n예: {}", samples.join(", ")));
    }
    if link.other_references > 0 {
        summary.push_str(&format!(
            "\n문단 끝 표시·겹침 글자 등 글자 밖의 저장 참조 {}개도 함께 옮깁니다.", link.other_references,
        ));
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

    /// Returns a formatting target whose style owns its record. A style that shares
    /// its record is first separated, as a separate undo step, after the user agrees:
    /// from other styles with the ranges the user picks, from numbering heads and
    /// bullets with all of its text.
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
        let picked = match &link.ownership {
            CharacterStyleOwnership::Owned => return Some(scope),
            CharacterStyleOwnership::ReferencedByResources => {
                let question = format!(
                    "글자 스타일: [{style}] {name}\n저장 모양 ID {}로 문단 번호 머리나 글머리표도 그려집니다.\n{}\n\n이 스타일의 글자를 모두 같은 모양의 새 레코드로 옮기면 정의를 바꿀 수 있습니다.\n번호 머리와 글머리표는 지금 모양을 그대로 유지하고, 글자의 모양도 지금은 바뀌지 않습니다.\n\n분리할까요? (되돌리기 한 단계)",
                    link.shape, link_summary(&link),
                );
                if !self.ask(hwnd, RESOURCES_TITLE, &question) {
                    return None;
                }
                None
            }
            CharacterStyleOwnership::SharedWithStyles(others) => {
                let declarations = self.preview.borrow().stored_body_styles().map(|(_, styles)| styles).unwrap_or_default();
                let characters = self.preview.borrow().stored_character_styles().unwrap_or_default();
                let shared: Vec<String> = others.iter().map(|id| {
                    declarations.iter().chain(&characters).find(|(candidate, _)| candidate == id)
                        .map_or_else(|| format!("[{id}]"), |(_, label)| format!("[{id}] {label}"))
                }).collect();
                let next = if link.linked.is_empty() {
                    "분리한 뒤 이 스타일을 적용한 글자부터 정의 변경이 반영됩니다."
                } else {
                    "이미 이 모양을 쓰는 글자는 어느 스타일에서 왔는지 파일에 남아 있지 않습니다.\n다음 목록에서 이 스타일로 옮길 글자를 고르면 분리와 함께 옮깁니다.\n고르지 않은 글자는 지금 모양을 그대로 유지합니다."
                };
                let question = format!(
                    "글자 스타일: [{style}] {name}\n저장 모양 ID {}를 다른 스타일도 선언합니다: {}\n\n이 스타일에 별도 모양을 만들어야 정의를 바꿀 수 있습니다.\n{next}\n\n별도 모양을 만들까요? (되돌리기 한 단계)",
                    link.shape, shared.join(", "),
                );
                if !self.ask(hwnd, DEDICATE_TITLE, &question) {
                    return None;
                }
                self.file_prompt.set(true);
                let picked = pick_separated_ranges(hwnd, &link);
                self.file_prompt.set(false);
                match picked {
                    Ok(Some(picked)) => Some(picked),
                    Ok(None) => return None,
                    Err(message) => {
                        self.set_notice(hwnd, message);
                        return None;
                    }
                }
            }
        };
        if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), &scope) {
            self.set_notice(hwnd, STALE);
            return None;
        }
        let mut separated = false;
        self.run_formatting_edit(hwnd, scope, |preview| {
            let result = match &picked {
                None => preview.separate_character_style_from_resources(version, style, link.definition),
                Some(picked) if picked.is_empty() => preview.dedicate_character_style(version, style, link.definition),
                Some(picked) => preview.separate_character_style_ranges(
                    version, style, link.definition, link.linked.len(), picked,
                ),
            };
            match result {
                Ok(()) => {
                    separated = true;
                    let moved = picked.as_ref().map_or(link.linked.len(), Vec::len);
                    preview.show_notice(&if moved == 0 {
                        "글자 스타일에 별도 모양을 만들었습니다.".to_owned()
                    } else {
                        format!("글자 스타일에 별도 모양을 만들고 글자 {moved}곳을 옮겼습니다.")
                    });
                }
                Err(DocumentError::StaleVersion) => preview.show_notice(STALE),
                Err(_) => preview.show_notice("글자 스타일에 별도 모양을 만들 수 없습니다."),
            }
        });
        if !separated || !self.drain_tsf(hwnd, false) {
            return None;
        }
        // The revision changed; the definition edit is checked against the new one.
        self.capture_formatting_target(hwnd)
    }

    fn ask(&self, hwnd: HWND, title: &str, question: &str) -> bool {
        self.file_prompt.set(true);
        let accepted = show_question(hwnd, title, question);
        self.file_prompt.set(false);
        accepted && !self.tsf_is_composing()
    }

    fn choose_character_definition_change(
        &self, hwnd: HWND, scope: &FormattingTarget, style: u8, name: String,
    ) -> Result<Option<DefinitionPlan>, &'static str> {
        let (version, link) = self.preview.borrow().character_style_link(style)
            .map_err(|_| "글자 스타일의 저장 연결을 확인할 수 없습니다.")?;
        if link.ownership != CharacterStyleOwnership::Owned {
            return Err("다른 스타일과 공유하는 정의는 바꿀 수 없습니다.");
        }
        // The wrapper moves the linked text of every story and the references
        // outside the text (paragraph ends, overlapped characters) together,
        // and refuses the edit if any stored reference would stay behind.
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

/// Lets the user pick which existing ranges on the shared record move with the
/// style. A row toggles its check mark and the list opens again; master page
/// rows cannot be picked. `None` when the list is closed.
fn pick_separated_ranges(hwnd: HWND, link: &CharacterStyleLink) -> Result<Option<Vec<usize>>, &'static str> {
    if link.linked.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let point = style_menu_position()?;
    let shown = link.linked.len().min(PICK_LIMIT);
    let mut chosen = vec![false; shown];
    loop {
        let mut rows: Vec<String> = link.linked[..shown].iter().zip(&chosen)
            .map(|(range, picked)| pick_label(range, *picked)).collect();
        if link.linked.len() > shown {
            rows.push(format!(
                "－ 외 {}곳은 목록에 없습니다. 분리한 뒤 이 스타일을 다시 적용하세요.", link.linked.len() - shown,
            ));
        }
        let count = chosen.iter().filter(|picked| **picked).count();
        rows.push(format!("고른 {count}곳을 이 스타일로 옮기고 분리"));
        rows.push("기존 글자는 그대로 두고 분리".to_owned());
        let labels: Vec<&str> = rows.iter().map(String::as_str).collect();
        let Some(row) = crate::preview::body_font_menu::choose_named_item(hwnd, point.x, point.y, &labels)
            .map_err(|_| "옮길 글자 목록을 열 수 없습니다.")? else { return Ok(None) };
        if row + 1 == labels.len() {
            return Ok(Some(Vec::new()));
        }
        if row + 2 == labels.len() {
            return Ok(Some(chosen.iter().enumerate().filter(|(_, picked)| **picked).map(|(index, _)| index).collect()));
        }
        if row < shown && link.linked[row].story != CharacterStyleStory::MasterPage {
            chosen[row] = !chosen[row];
        }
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

    #[test]
    fn n012_definition_summary_counts_every_story_and_marks_picks() {
        use jueony_editor_native::Paragraph;
        let range = |story, in_table, text: &str| CharacterStyleLinkedRange {
            anchor: Paragraph { section: 0, index: 1 }, story, in_table, bytes: 0..text.len(), text: text.into(),
        };
        let link = CharacterStyleLink {
            shape: 7, definition: [0; 32], ownership: CharacterStyleOwnership::Owned,
            linked: vec![
                range(CharacterStyleStory::Body, false, "본문"),
                range(CharacterStyleStory::Body, true, "셀"),
                range(CharacterStyleStory::Header, false, "머리"),
                range(CharacterStyleStory::Footnote, false, "각주"),
            ],
            other_references: 2,
        };
        let summary = link_summary(&link);
        assert!(summary.starts_with("연결된 글자: 4곳 (본문 1곳, 본문 표 셀 1곳, 머리말 1곳, 각주 1곳)"), "{summary}");
        assert!(summary.contains("예: \"본문\", \"셀\", \"머리\", …"), "{summary}");
        assert!(summary.contains("저장 참조 2개"), "{summary}");
        assert_eq!(pick_label(&link.linked[2], true), "☑ 머리말 · 1구역 2문단 · \"머리\"");
        assert_eq!(pick_label(&link.linked[1], false), "☐ 본문 표 셀 · 1구역 2문단 · \"셀\"");
        let master = range(CharacterStyleStory::MasterPage, false, "바탕");
        assert_eq!(pick_label(&master, true), "－ 바탕쪽 · \"바탕\" (옮길 수 없음)");
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_character_style_definition_test.rs"]
mod tests;
