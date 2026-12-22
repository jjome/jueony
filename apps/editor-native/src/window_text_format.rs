//! Runs 서식's direct commands: 형광펜, 자간·장평, 글자 테두리, 글자 색, 문단 switches, lists,
//! 탭 넣기/빼기, 스타일 11~20, 스타일마당 and the 표 만들기 grid. Each works wherever the caret or
//! block stands (body, table cells, text boxes, 머리말/꼬리말 and notes) and is one undo step.

use super::*;
use crate::preview::{BodyList, ListToggled};
use crate::preview::text_format::ParagraphSwitch;
use jueony_editor_native::text_format::{NewList, NumberingSpec, ParagraphHead};

/// Ctrl+M's colours in Hangul: K 검정, R 빨강, B 파랑, D 자주, G 초록, Y 노랑, C 청록, W 흰색.
pub(super) static COLOUR_KEYS: [(u8, MenuCommand); 8] = [
    (b'K', MenuCommand::TextColourBlack), (b'R', MenuCommand::TextColourRed), (b'B', MenuCommand::TextColourBlue),
    (b'D', MenuCommand::TextColourPurple), (b'G', MenuCommand::TextColourGreen), (b'Y', MenuCommand::TextColourYellow),
    (b'C', MenuCommand::TextColourCyan), (b'W', MenuCommand::TextColourWhite),
];

/// The style commands of Ctrl+Alt+1 to Ctrl+Alt+0: 스타일 목록's 11th to 20th.
pub(super) const LATER_STYLES: [MenuCommand; 10] = [
    MenuCommand::ApplyStyle11, MenuCommand::ApplyStyle12, MenuCommand::ApplyStyle13, MenuCommand::ApplyStyle14, MenuCommand::ApplyStyle15,
    MenuCommand::ApplyStyle16, MenuCommand::ApplyStyle17, MenuCommand::ApplyStyle18, MenuCommand::ApplyStyle19, MenuCommand::ApplyStyle20,
];

fn colour_of(command: MenuCommand) -> Option<[u8; 3]> {
    Some(match command {
        MenuCommand::TextColourBlack => [0, 0, 0],
        MenuCommand::TextColourRed => [255, 0, 0],
        MenuCommand::TextColourBlue => [0, 0, 255],
        // Hangul 2024 (12-22): 자주 is #993366 and 청록 #008080.
        MenuCommand::TextColourPurple => [0x99, 0x33, 0x66],
        MenuCommand::TextColourGreen => [0, 128, 0],
        MenuCommand::TextColourYellow => [255, 255, 0],
        MenuCommand::TextColourCyan => [0x00, 0x80, 0x80],
        MenuCommand::TextColourWhite => [255, 255, 255],
        _ => return None,
    })
}

/// 형광펜's colour when its button is pressed without choosing one.
const HIGHLIGHT: [u8; 3] = [255, 255, 0];

impl WindowState {
    /// Runs one of these commands; false leaves any other command to the menu's own dispatch.
    pub(super) fn run_text_format_command(&self, hwnd: HWND, command: MenuCommand) -> bool {
        if let Some(rgb) = colour_of(command) {
            self.format_text_key(hwnd, |preview| preview.colour_characters(rgb));
            return true;
        }
        if let Some(position) = LATER_STYLES.iter().position(|style| *style == command) {
            self.apply_listed_style(hwnd, 10 + position);
            return true;
        }
        match command {
            MenuCommand::HighlightText => self.format_text_key(hwnd, |preview| preview.highlight_characters(HIGHLIGHT)),
            MenuCommand::RemoveHighlight => self.format_text_key(hwnd, |preview| preview.highlight_characters([255, 255, 255])),
            MenuCommand::HighlightColour => self.choose_highlight(hwnd),
            MenuCommand::PreviousHighlight => self.visit_highlight(hwnd, false),
            MenuCommand::NextHighlight => self.visit_highlight(hwnd, true),
            MenuCommand::NarrowerSpacing => self.format_text_key(hwnd, |preview| preview.step_character_width(-1, 0)),
            MenuCommand::WiderSpacing => self.format_text_key(hwnd, |preview| preview.step_character_width(1, 0)),
            MenuCommand::NarrowerRatio => self.format_text_key(hwnd, |preview| preview.step_character_width(0, -1)),
            MenuCommand::WiderRatio => self.format_text_key(hwnd, |preview| preview.step_character_width(0, 1)),
            MenuCommand::CharacterBorder => self.format_text_key(hwnd, Preview::toggle_character_border),
            MenuCommand::Strikethrough => self.format_text_key(hwnd, Preview::toggle_strike),
            MenuCommand::SingleLineInput => self.switch_paragraph(hwnd, ParagraphSwitch::SingleLine, "한 줄로 입력"),
            MenuCommand::KeepWithNextParagraph => self.switch_paragraph(hwnd, ParagraphSwitch::KeepWithNext, "다음 문단과 함께"),
            MenuCommand::ProtectParagraph => self.switch_paragraph(hwnd, ParagraphSwitch::KeepLines, "문단 보호"),
            MenuCommand::ParagraphLeftToRight => self.direct_paragraph(hwnd, false),
            MenuCommand::ParagraphRightToLeft => self.direct_paragraph(hwnd, true),
            MenuCommand::ToggleNumbering => self.toggle_paragraph_list(hwnd, BodyList::Numbering),
            MenuCommand::ToggleBullet => self.toggle_paragraph_list(hwnd, BodyList::Bullet),
            MenuCommand::TogglePictureBullet => self.toggle_picture_bullet(hwnd),
            MenuCommand::PictureBulletDialog => self.open_number_bullet_dialog(hwnd, crate::bullet_dialog::Tab::Picture),
            MenuCommand::BulletDialog => self.open_number_bullet_dialog(hwnd, crate::bullet_dialog::Tab::Bullet),
            MenuCommand::InsertLineTabs => self.tab_lines(hwnd, true),
            MenuCommand::RemoveLineTabs => self.tab_lines(hwnd, false),
            MenuCommand::StyleMadang => self.open_style_madang(hwnd),
            MenuCommand::InsertTableGrid => self.open_table_grid(hwnd, None),
            _ => return false,
        }
        true
    }

    /// One change of shape by a key or menu row, after any composition is done.
    fn format_text_key(&self, hwnd: HWND, edit: impl FnOnce(&mut Preview)) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 서식을 바꾸세요.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 서식은 바꿀 수 없습니다.");
        }
        self.run_edit_key(hwnd, edit);
        self.refresh_chrome();
    }

    fn choose_highlight(&self, hwnd: HWND) {
        let point = super::window_chrome::list_point();
        if let Some(rgb) = crate::color_palette::pick_colour(hwnd, point) {
            self.format_text_key(hwnd, |preview| preview.highlight_characters(rgb));
        }
    }

    fn visit_highlight(&self, hwnd: HWND, forward: bool) {
        if self.tsf_is_composing() {
            return;
        }
        let target = std::cell::Cell::new(None);
        self.run_edit_key(hwnd, |preview| target.set(preview.go_to_highlight(forward)));
        if let Some(rect) = target.take() {
            self.reveal_search_match(hwnd, rect.page_index, [rect, rect]);
        }
    }

    fn switch_paragraph(&self, hwnd: HWND, switch: ParagraphSwitch, name: &str) {
        let on = std::cell::Cell::new(None);
        self.format_text_key(hwnd, |preview| on.set(preview.switch_paragraph(switch)));
        if let Some(on) = on.get() {
            self.set_notice(hwnd, &format!("{name}: {}", if on { "켬" } else { "끔" }));
        }
    }

    /// 왼쪽에서 오른쪽 and 오른쪽에서 왼쪽, once 환경 설정 shows them.
    fn direct_paragraph(&self, hwnd: HWND, rtl: bool) {
        if !crate::phrases::preference(crate::phrases::RTL_DIRECTION) {
            return self.set_notice(hwnd, "환경 설정 › 편집의 ‘RTL 언어 글자 방향 변경 옵션 표시’를 켜면 문단 방향을 바꿀 수 있습니다.");
        }
        self.format_text_key(hwnd, |preview| preview.set_paragraph_rtl(rtl));
    }

    fn toggle_picture_bullet(&self, hwnd: HWND) {
        let outcome = std::cell::Cell::new(None);
        self.format_text_key(hwnd, |preview| outcome.set(Some(preview.toggle_picture_bullet())));
        match outcome.take() {
            Some(Ok(Some(ListToggled::On))) => self.set_notice(hwnd, "그림 글머리표를 적용했습니다."),
            Some(Ok(Some(ListToggled::Off))) => self.set_notice(hwnd, "그림 글머리표를 해제했습니다."),
            // The document has no picture bullet yet: the dialog's tab offers one.
            Some(Ok(None)) => self.open_number_bullet_dialog(hwnd, crate::bullet_dialog::Tab::Picture),
            Some(Err(_)) => self.set_notice(hwnd, "이 위치에는 그림 글머리표를 적용할 수 없습니다."),
            None => {}
        }
    }

    fn tab_lines(&self, hwnd: HWND, add: bool) {
        self.format_text_key(hwnd, |preview| match preview.tab_block_lines(add) {
            Ok(true) => {}
            Ok(false) => preview.show_notice("줄 앞에 뺄 탭이 없습니다."),
            Err(_) => preview.show_notice("이 위치에는 줄마다 탭을 넣거나 뺄 수 없습니다."),
        });
    }

    /// Applies 스타일 목록's style number `position` (from 0), as Hangul's number keys do.
    pub(super) fn apply_listed_style(&self, hwnd: HWND, position: usize) {
        self.format_text_key(hwnd, |preview| {
            let Some((id, name)) = preview.stored_body_styles().ok().and_then(|(_, styles)| styles.into_iter().nth(position)) else {
                return preview.show_notice(format!("{}번째 스타일이 없습니다.", position + 1));
            };
            if preview.apply_style_id(id).is_err() {
                preview.show_notice(format!("현재 문단에 '{name}' 스타일을 적용할 수 없습니다."));
            }
        });
    }

    /// 개요 적용/해제 (`step` 0) and 한 수준 증가/감소 in a cell, text box, 머리말/꼬리말 or note.
    pub(super) fn step_story_outline(&self, hwnd: HWND, step: i8) {
        self.format_text_key(hwnd, |preview| {
            let Ok(head) = preview.format_look().map(|look| look.head) else {
                return preview.show_notice("현재 문단의 개요 수준을 바꿀 수 없습니다.");
            };
            let stepped = |level: u8| u8::try_from(i16::from(level) + i16::from(step)).ok().filter(|level| *level < 7);
            let next = match head {
                ParagraphHead::Outline(_) if step == 0 => Some(ParagraphHead::None),
                _ if step == 0 => Some(ParagraphHead::Outline(0)),
                ParagraphHead::Outline(level) => stepped(level).map(ParagraphHead::Outline),
                ParagraphHead::Number(id, level) => stepped(level).map(|level| ParagraphHead::Number(id, level)),
                _ => None,
            };
            let Some(next) = next else {
                return preview.show_notice("더 바꿀 문단 수준이 없습니다.");
            };
            if preview.apply_list_head(next).is_err() {
                preview.show_notice("현재 문단의 개요 수준을 바꿀 수 없습니다.");
            }
        });
    }

    /// 스타일 in a cell, text box, 머리말/꼬리말 or note: the same window as in the body.
    pub(super) fn choose_story_style(&self, hwnd: HWND) {
        let (declarations, current, details) = {
            let preview = self.preview.borrow();
            let (Ok((_, declarations)), Ok(look)) = (preview.stored_body_styles(), preview.format_look()) else {
                drop(preview);
                return self.set_notice(hwnd, "이 위치에서는 스타일을 바꿀 수 없습니다.");
            };
            let details = declarations.iter().map(|(id, _)| preview.paragraph_style_details(*id)).collect();
            (declarations, look.style, details)
        };
        let keys = declarations.iter().map(|(_, name)| super::window_body_style::default_style_key_label(name)).collect();
        self.file_prompt.set(true);
        let choice = crate::style_dialog::choose_style(hwnd, declarations, current, details, keys);
        self.file_prompt.set(false);
        match choice {
            Some(crate::style_dialog::StyleChoice::Apply(id)) => self.format_text_key(hwnd, |preview| {
                if preview.apply_style_id(id).is_err() {
                    preview.show_notice("현재 선택 문단에 스타일을 적용할 수 없습니다.");
                }
            }),
            Some(crate::style_dialog::StyleChoice::Command(command)) => unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(command as usize), LPARAM(0),
                );
            },
            None => {}
        }
    }

    /// 스타일마당: one of the built-in sets over the document's styles.
    fn open_style_madang(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::style_madang_dialog::choose(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(index) = chosen {
            self.apply_style_madang(hwnd, index);
        }
    }

    /// A tile of the ribbon's style gallery: paragraph style `id` on the caret's or block's paragraphs.
    pub(super) fn apply_gallery_style(&self, hwnd: HWND, id: u8) {
        self.format_text_key(hwnd, |preview| {
            if preview.apply_style_id(id).is_err() {
                preview.show_notice("현재 선택 문단에 스타일을 적용할 수 없습니다.");
            }
        });
        self.refresh_file_view(hwnd);
    }

    /// Puts built-in style set `index` (of [`crate::style_madang_dialog::set_names`]) on the document.
    pub(super) fn apply_style_madang(&self, hwnd: HWND, index: usize) {
        let Some(entries) = crate::style_madang_dialog::set_entries(index) else { return };
        self.format_text_key(hwnd, |preview| match preview.apply_style_set(&entries) {
            Ok(true) => preview.show_notice("스타일마당을 적용했습니다."),
            Ok(false) => preview.show_notice("문서의 스타일이 이미 이 스타일마당과 같습니다."),
            Err(_) => preview.show_notice("이 문서의 스타일은 바꿀 수 없습니다."),
        });
        self.refresh_file_view(hwnd);
    }

    /// 표 만들기's grid under `anchor` (screen pixels; the pointer without one).
    pub(super) fn open_table_grid(&self, hwnd: HWND, anchor: Option<POINT>) {
        use crate::table_grid_popup::{GridPick, pick_size};
        let point = super::window_chrome::list_point();
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let picked = pick_size(hwnd, anchor.unwrap_or(point));
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match picked {
            Some(GridPick::Window) => self.insert_table(hwnd),
            Some(GridPick::Table { rows, columns }) => {
                if !self.active_document_allows_cell_edit() {
                    return self.set_notice(hwnd, "보호된 문서에는 표를 만들 수 없습니다.");
                }
                self.run_edit_key(hwnd, |preview| {
                    let made = if preview.can_insert_table_in_cell() {
                        preview.insert_table_in_cell(rows, columns)
                    } else {
                        preview.body_insertion().and_then(|base| {
                            preview.insert_table(base, jueony_editor_native::TableDimensions { rows, columns }, None)
                        })
                    };
                    if made.is_err() {
                        preview.show_notice("이 위치에는 표를 만들 수 없습니다.");
                    }
                });
                self.refresh_file_view(hwnd);
            }
            None => {}
        }
    }

    /// Puts what 글머리표 및 문단 번호 chose on the paragraphs of the caret or block, in any story.
    pub(super) fn put_paragraph_list(&self, hwnd: HWND, chosen: std::result::Result<ParagraphHead, NewList>) {
        self.format_text_key(hwnd, |preview| {
            let done = match chosen {
                Ok(head) => preview.apply_list_head(head),
                Err(list) => preview.apply_new_list(list),
            };
            match done {
                Ok(()) => {}
                Err(DocumentError::InvalidRange) => preview.show_notice("이 글머리표나 번호 모양은 쓸 수 없습니다."),
                Err(_) => preview.show_notice("현재 문단에 문단 번호나 글머리표를 적용할 수 없습니다."),
            }
        });
    }

    /// 사용자 정의 on 문단 번호: edits a copy of `spec` and puts it on the paragraphs.
    pub(super) fn define_numbering(&self, hwnd: HWND, spec: NumberingSpec) {
        self.file_prompt.set(true);
        let defined = crate::numbering_define_dialog::define(hwnd, spec);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(spec) = defined {
            self.put_paragraph_list(hwnd, Err(NewList::Numbering { spec, level: 0 }));
        }
    }

    /// 사용자 정의 on 글머리표: any one character of 문자표.
    pub(super) fn define_bullet(&self, hwnd: HWND) {
        self.file_prompt.set(true);
        let typed = crate::symbol_table_dialog::choose_characters(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(character) = typed.and_then(|typed| typed.chars().find(|ch| !ch.is_whitespace())) {
            self.put_paragraph_list(hwnd, Err(NewList::Bullet(character)));
        }
    }

    /// 사용자 정의 on 그림 글머리표: a PNG or JPEG file.
    pub(super) fn define_picture_bullet(&self, hwnd: HWND) {
        let path = match crate::image_file_dialog::open_picture(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        match read_png(&path) {
            Ok(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) => {
                self.put_paragraph_list(hwnd, Err(NewList::PictureBullet(bytes)));
            }
            _ => self.set_notice(hwnd, "그림 글머리표에는 PNG나 JPEG 그림을 쓰세요."),
        }
    }
}
