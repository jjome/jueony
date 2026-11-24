use jueony_editor_native::{ParagraphNumbering, ParagraphTabStop, ParagraphTabs};

use super::{HWND, WindowState};

const ALIGNMENTS: [&str; 4] = ["왼쪽", "오른쪽", "가운데", "소수점"];

impl WindowState {
    pub(super) fn change_paragraph_bullet(&self, hwnd: HWND) {
        use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let target = self.preview.borrow().bullet_target();
        let Ok((version, paragraph, current)) = target else {
            return self.set_notice(hwnd, "문자 글머리표를 편집할 일반 본문 문단을 확인하세요.");
        };
        let choices = self.preview.borrow().bullet_choices(version);
        let Ok(choices) = choices else {
            return self.set_notice(hwnd, "문서의 글머리표 정의를 읽을 수 없습니다.");
        };
        if choices.len() == 1 {
            return self.set_notice(hwnd, "문서에 저장된 문자 글머리표가 없습니다.");
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return self.set_notice(hwnd, "글머리표 메뉴 위치를 확인할 수 없습니다.");
        }
        self.file_prompt.set(true);
        let selected = crate::preview::body_font_menu::choose_declaration(
            hwnd, point.x, point.y, &choices, Some(current.unwrap_or(0)),
        );
        self.file_prompt.set(false);
        match selected {
            Ok(Some(id)) => self.run_edit_key(hwnd, |preview| {
                if preview.apply_bullet(version, paragraph, (id != 0).then_some(id)).is_err() {
                    preview.show_notice("현재 문단에 글머리표를 적용할 수 없습니다.");
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "글머리표 메뉴를 열 수 없습니다."),
        }
    }

    pub(super) fn change_paragraph_numbering(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().current_paragraph_numbering();
        let Ok((version, paragraph, original, definitions)) = captured else {
            return self.set_notice(hwnd, "번호를 편집할 일반 본문 문단을 확인하세요.");
        };
        if definitions == 0 {
            return self.set_notice(hwnd, "문서에 저장된 문단 번호 정의가 없습니다.");
        }
        let initial = original.map_or_else(|| "0".to_owned(), |numbering| {
            format!("{}:{}", numbering.definition_id, numbering.level + 1)
        });
        let label = format!("정의 번호 1–{definitions}:수준 1–7 (해제는 0)");
        self.file_prompt.set(true);
        let edited = crate::story_dialog::edit_single_line(hwnd, "문단 번호 설정", &label, &initial);
        self.file_prompt.set(false);
        let input = match edited {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 번호 설정 창을 열 수 없습니다."),
        };
        let numbering = if input.trim() == "0" {
            None
        } else {
            let value = input.split_once(':').and_then(|(definition, level)| {
                let definition_id = definition.trim().parse::<u16>().ok()?;
                let level = level.trim().parse::<u8>().ok()?;
                (definition_id != 0 && definition_id <= definitions && (1..=7).contains(&level))
                    .then(|| ParagraphNumbering { definition_id, level: level - 1 })
            });
            let Some(numbering) = value else {
                return self.set_notice(hwnd, "저장된 정의 번호와 1–7 수준을 확인하세요.");
            };
            Some(numbering)
        };
        self.run_edit_key(hwnd, |preview| {
            if preview.apply_paragraph_numbering(version, paragraph, numbering).is_err() {
                preview.show_notice("현재 문단에 번호를 적용할 수 없습니다.");
            }
        });
    }

    pub(super) fn change_paragraph_tabs(&self, hwnd: HWND) {
        let Ok((version, paragraph, original)) = self.preview.borrow().current_paragraph_tabs() else {
            return self.set_notice(hwnd, "일반 본문 문단의 탭 설정을 읽을 수 없습니다.");
        };
        let Some(initial) = format_tabs(&original) else {
            return self.set_notice(hwnd, "현재 문단의 탭 종류를 편집할 수 없습니다.");
        };
        let edited = crate::story_dialog::edit_single_line(
            hwnd, "문단 탭 위치", "자동 탭(0/1); 위치(HWPUNIT):정렬:채움(0–3)", &initial,
        );
        let text = match edited {
            Ok(Some(text)) => text,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 탭 위치 창을 열 수 없습니다."),
        };
        let Some(tabs) = parse_tabs(&text) else {
            return self.set_notice(hwnd, "자동 탭과 위치:정렬:채움을 세미콜론으로 나누어 입력하세요.");
        };
        let result = self.preview.borrow_mut().apply_paragraph_tabs(version, paragraph, tabs);
        if result.is_err() {
            self.set_notice(hwnd, "현재 문단에 탭 위치를 적용할 수 없습니다.");
        } else {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }
}

fn format_tabs(tabs: &ParagraphTabs) -> Option<String> {
    let mut fields = vec![
        format!("자동왼쪽:{}", u8::from(tabs.auto_left)),
        format!("자동오른쪽:{}", u8::from(tabs.auto_right)),
    ];
    for stop in &tabs.stops {
        let alignment = ALIGNMENTS.get(usize::from(stop.alignment))?;
        fields.push(format!("{}:{}:{}", stop.position, alignment, stop.leader));
    }
    Some(fields.join("; "))
}

fn parse_tabs(text: &str) -> Option<ParagraphTabs> {
    let mut fields = text.split(';').map(str::trim);
    let flag = |field: &str, name: &str| match field.strip_prefix(name)?.trim() {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    };
    let auto_left = flag(fields.next()?, "자동왼쪽:")?;
    let auto_right = flag(fields.next()?, "자동오른쪽:")?;
    let stops = fields.map(|field| {
        let mut parts = field.split(':').map(str::trim);
        let position = parts.next()?.parse::<u32>().ok().filter(|pos| (1..=283465).contains(pos))?;
        let name = parts.next()?;
        let alignment = ALIGNMENTS.iter().position(|&entry| entry == name)? as u8;
        let leader = parts.next()?.parse::<u8>().ok().filter(|&code| code <= 3)?;
        parts.next().is_none().then_some(ParagraphTabStop { position, alignment, leader })
    }).collect::<Option<Vec<_>>>()?;
    if stops.len() > 32 || stops.windows(2).any(|pair| pair[0].position >= pair[1].position) {
        return None;
    }
    Some(ParagraphTabs { stops, auto_left, auto_right })
}
