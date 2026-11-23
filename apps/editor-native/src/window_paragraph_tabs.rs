use jueony_editor_native::{ParagraphTabStop, ParagraphTabs};

use super::{HWND, WindowState};

const ALIGNMENTS: [&str; 4] = ["왼쪽", "오른쪽", "가운데", "소수점"];

impl WindowState {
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
