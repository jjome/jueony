//! 조판 부호 지우기, 필드 지우기, 찾아가기 with its 이전·다음 buttons, 차례, 참고 문헌, 상용구 항목,
//! 문서 속성 삽입, 로마자로 바꾸기 and 외래어 표기.

use super::*;
use crate::contents_dialog::Place;
use crate::control_codes_dialog::FieldScope;
use crate::preview::{BrowseBy, ItemPart, MarkPlace};
use jueony_editor_native::FieldInputSpec;

thread_local! {
    /// What 이전·다음 찾아가기 move by: what was gone to last, 쪽 at first.
    static BROWSE: RefCell<BrowseBy> = RefCell::new(BrowseBy::Page);
}

/// A 상용구 항목 in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Page,
    Total,
    PageOfTotal,
    Author,
    Title,
    LastSavedBy,
    Created,
    LastSaved,
    LastPrinted,
    FileName,
    FilePath,
    AuthorPageDate,
}

fn confirm(owner: HWND, question: &str, title: &str) -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDYES, MB_ICONQUESTION, MB_YESNOCANCEL, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(question), wide(title));
    match unsafe { MessageBoxW(Some(owner), PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_YESNOCANCEL | MB_ICONQUESTION) } {
        IDYES => Some(true),
        IDNO => Some(false),
        _ => None,
    }
}

/// What Hangul's fields of stored times are named.
const STORED_FIELDS: [(&str, &str); 3] = [("마지막 저장한 사람", "$lastsaveby"), ("만든 날짜", "$createtime"), ("마지막 저장한 날짜", "$modifiedtime")];

thread_local! {
    /// 찾아가기 was used after the last 찾기, so 다시 찾기 repeats it.
    static REPEATS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn repeats_go_to() -> bool {
    REPEATS.get()
}

/// A search began: 다시 찾기 repeats that.
pub(super) fn let_go_to_go() {
    REPEATS.set(false);
}

impl WindowState {
    /// Runs a dialog with the window's input held, as every dialog here does.
    fn ask_story_tool<T>(&self, hwnd: HWND, dialog: impl FnOnce() -> Option<T>) -> Option<T> {
        self.file_prompt.set(true);
        let answer = dialog();
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        answer
    }

    fn story_input_ready(&self, hwnd: HWND) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && self.drain_tsf(hwnd, false)
    }

    fn story_changed(&self, hwnd: HWND, message: impl Into<String>) {
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.set_notice(hwnd, message);
        self.refresh_file_view(hwnd);
    }

    /// Hangul's 조판 부호 지우기 over the block, the chosen object, or the whole document, all at
    /// once or one by one.
    pub(super) fn remove_body_control_codes(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let kinds = self.preview.borrow().control_kinds();
        let Some(choice) = self.ask_story_tool(hwnd, || crate::control_codes_dialog::choose_control_codes(hwnd, kinds)) else { return };
        let marks = self.preview.borrow().marks_of(&choice.labels);
        if marks.is_empty() {
            return self.set_notice(hwnd, "지울 조판 부호가 없습니다.");
        }
        let marks = if choice.one_by_one { self.confirm_marks(hwnd, marks, "조판 부호 지우기") } else { marks };
        self.remove_marks(hwnd, &marks, None, "조판 부호");
    }

    /// Shows each mark and asks whether it goes; 취소 stops with those chosen so far.
    fn confirm_marks(&self, hwnd: HWND, marks: Vec<MarkPlace>, title: &str) -> Vec<MarkPlace> {
        let mut chosen = Vec::new();
        let count = marks.len();
        for (index, mark) in marks.into_iter().enumerate() {
            let bounds = self.preview.borrow_mut().show_mark(&mark);
            let page = self.preview.borrow().page().map(|page| page.index);
            if let (Some(bounds), Some(page)) = (bounds, page) {
                self.reveal_search_match(hwnd, page, bounds);
            }
            invalidate(hwnd);
            let _ = unsafe { windows::Win32::Graphics::Gdi::UpdateWindow(hwnd) };
            let question = format!("{}의 [{}]을(를) 지울까요? ({} / {count})", Preview::mark_place_name(&mark), mark.control.label, index + 1);
            match self.ask_story_tool(hwnd, || confirm(hwnd, &question, title)) {
                Some(true) => chosen.push(mark),
                Some(false) => {}
                None => break,
            }
        }
        self.preview.borrow_mut().hide_cell_search_highlight();
        chosen
    }

    fn remove_marks(&self, hwnd: HWND, marks: &[MarkPlace], keep_text: Option<bool>, what: &str) {
        if marks.is_empty() {
            invalidate(hwnd);
            return;
        }
        let result = self.preview.borrow_mut().remove_marks(marks, keep_text);
        match result {
            Ok((0, _)) => self.set_notice(hwnd, format!("지울 {what}가 없습니다.")),
            Ok((removed, 0)) => self.story_changed(hwnd, format!("{what} {removed}개를 지웠습니다.")),
            Ok((removed, kept)) => self.story_changed(hwnd, format!("{what} {removed}개를 지웠습니다. 다시 쓸 수 없는 문단의 {kept}개는 남겼습니다.")),
            Err(_) => self.set_notice(hwnd, format!("{what}를 지울 수 없습니다.")),
        }
    }

    /// 필드 지우기: the field at the caret, those of the block or every field, with or without
    /// their text.
    pub(super) fn remove_body_fields(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let (here, block) = {
            let preview = self.preview.borrow();
            (preview.field_at_caret(), preview.has_marked_area())
        };
        let Some((scope, keep)) = self.ask_story_tool(hwnd, || crate::control_codes_dialog::choose_fields(hwnd, here.is_some(), block)) else { return };
        let marks = match scope {
            FieldScope::Here => here.into_iter().collect(),
            FieldScope::Block => self.preview.borrow().fields_in_area(),
            FieldScope::Document => self.preview.borrow().document_fields(),
        };
        if marks.is_empty() {
            return self.set_notice(hwnd, "지울 필드가 없습니다.");
        }
        self.remove_marks(hwnd, &marks, Some(keep), "필드");
    }

    /// 찾아가기 (Alt+G).
    pub(super) fn go_to_place(&self, hwnd: HWND) {
        self.go_to_place_by(hwnd, None);
    }

    /// 찾아가기 with a kind already chosen (0 쪽 … 5 책갈피); what is gone to becomes what 이전·다음
    /// 찾아가기 move by.
    pub(super) fn go_to_place_by(&self, hwnd: HWND, mode: Option<u16>) {
        use crate::go_to_dialog::{Places, Target};
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let (places, lines, owner) = {
            let preview = self.preview.borrow();
            if preview.body_insertion().is_err() {
                drop(preview);
                return self.set_notice(hwnd, "찾아가기는 본문에서 쓸 수 있습니다.");
            }
            let lines = preview.line_starts();
            let places = Places {
                pages: preview.page_count().unwrap_or(1).max(1),
                current_page: preview.page().map_or(0, |page| page.index),
                sections: preview.body_section_count().max(1),
                current_section: preview.body_insertion().map_or(0, |(_, at)| at.paragraph.section),
                lines: lines.len(),
                current_line: preview.current_line(&lines),
                styles: preview.document_styles().into_iter().map(|(id, name, _)| (id, name)).collect(),
                codes: preview.code_names(),
                bookmarks: preview.body_bookmark_places().into_iter().map(|(name, _)| name).collect(),
                mode: mode.unwrap_or_else(|| BROWSE.with_borrow(browse_mode)),
            };
            (places, lines, preview.bookmark_navigation_owner())
        };
        let Some(chosen) = self.ask_story_tool(hwnd, || crate::go_to_dialog::choose(hwnd, places)) else { return };
        let (by, result) = {
            let mut preview = self.preview.borrow_mut();
            match chosen {
                Target::Bookmark(name) => (BrowseBy::Bookmark, preview.navigate_to_named_bookmark(owner, &name)),
                Target::Page(index) => {
                    (BrowseBy::Page, preview.page_start_position(index).and_then(|at| preview.go_to_body_position(at)).map(|()| true))
                }
                Target::Section(index) => {
                    (BrowseBy::Section, preview.section_start_position(index).and_then(|at| preview.go_to_body_position(at)).map(|()| true))
                }
                Target::Line(index) => {
                    let result = lines.get(index).copied().ok_or(DocumentError::InvalidRange).and_then(|at| preview.go_to_body_position(at));
                    (BrowseBy::Line, result.map(|()| true))
                }
                Target::Style(id) => (BrowseBy::Style(id), preview.go_to_first(&BrowseBy::Style(id))),
                Target::Code(name) => (BrowseBy::Code(name.clone()), preview.go_to_first(&BrowseBy::Code(name))),
            }
        };
        BROWSE.set(by);
        REPEATS.set(true);
        self.finish_browse(hwnd, result);
    }

    fn finish_browse(&self, hwnd: HWND, result: std::result::Result<bool, DocumentError>) {
        match result {
            Err(_) => self.set_notice(hwnd, "그 위치로 갈 수 없습니다."),
            Ok(false) => self.set_notice(hwnd, "찾는 것이 문서에 없습니다."),
            result => self.finish_bookmark_navigation(hwnd, result),
        }
    }

    /// The 이전 (`forward` false) and 다음 찾아가기 buttons.
    pub(super) fn browse_place(&self, hwnd: HWND, forward: bool) {
        let by = BROWSE.with_borrow(Clone::clone);
        if by == BrowseBy::Page {
            return self.navigate_document_page(hwnd, if forward { PageDirection::Next } else { PageDirection::Previous });
        }
        if !self.story_input_ready(hwnd) {
            return;
        }
        let result = self.preview.borrow_mut().browse_to(&by, forward);
        match result {
            Ok(false) => self.set_notice(hwnd, format!("{} 더 없습니다.", match (&by, forward) {
                (BrowseBy::Section, _) => "구역이",
                (BrowseBy::Line, _) => "줄이",
                (BrowseBy::Style(_), _) => "그 스타일의 글이",
                (BrowseBy::Code(_), _) => "그 조판 부호가",
                (BrowseBy::Bookmark, _) => "책갈피가",
                (BrowseBy::Page, _) => "쪽이",
            })),
            result => self.finish_browse(hwnd, result),
        }
    }

    /// 찾아가기 단위: 쪽, 구역, 줄 and 책갈피 are set at once; 스타일 and 조판 부호 ask which one.
    pub(super) fn browse_by(&self, hwnd: HWND, mode: u16) {
        let by = match mode {
            0 => BrowseBy::Page,
            1 => BrowseBy::Section,
            2 => BrowseBy::Line,
            5 => BrowseBy::Bookmark,
            _ => return self.go_to_place_by(hwnd, Some(mode)),
        };
        BROWSE.set(by);
        self.set_notice(hwnd, format!("이전·다음 찾아가기 단추가 {} 단위로 움직입니다.", ["쪽", "구역", "줄", "", "", "책갈피"][usize::from(mode)]));
    }

    /// Hangul's 차례 만들기.
    pub(super) fn make_body_contents(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        if self.preview.borrow().body_insertion().is_err() {
            return self.set_notice(hwnd, "차례를 만들 본문 위치에 선택 없이 커서를 놓으세요.");
        }
        let styles = self.preview.borrow().document_styles().into_iter().filter(|(_, _, character)| !character).map(|(id, name, _)| (id, name)).collect();
        let Some(choice) = self.ask_story_tool(hwnd, || crate::contents_dialog::choose_contents(hwnd, styles)) else { return };
        if self.preview.borrow().gather_contents(&choice.contents).is_empty() {
            return self.set_notice(hwnd, "차례로 모을 제목이나 표·그림·수식이 없습니다. 제목 문단에 개요 수준이나 스타일을 정하거나 제목 차례 표시를 넣으세요.");
        }
        match choice.place {
            Place::NewDocument => return self.open_contents_document(hwnd, &choice.contents),
            Place::NewSection => {
                let split = self.preview.borrow_mut().insert_section_break();
                if !split {
                    return invalidate(hwnd);
                }
            }
            Place::Caret => {}
        }
        let result = self.preview.borrow_mut().make_contents(&choice.contents, choice.as_field);
        match result {
            Ok(count) => self.story_changed(hwnd, format!("항목 {count}개로 차례를 만들었습니다.")),
            Err(_) => self.set_notice(hwnd, "이 위치에는 차례를 넣을 수 없습니다. 본문 문단에 커서를 놓으세요."),
        }
    }

    /// 만들 위치 › 새 탭: the list as text in a new document.
    fn open_contents_document(&self, hwnd: HWND, contents: &crate::contents_field::Contents) {
        let body = self.preview.borrow().gather_contents(contents).into_iter()
            .map(|line| format!("{}{}", "  ".repeat(usize::from(line.level)), line.text)).collect::<Vec<_>>().join("\n");
        let Ok(defaults) = self.new_document_defaults() else {
            return self.set_notice(hwnd, "새 문서 기본값을 읽을 수 없습니다.");
        };
        match Preview::new_body_draft(defaults, &body) {
            Ok(preview) => {
                if self.publish_document_tab(hwnd, preview) {
                    self.set_notice(hwnd, "차례를 새 문서로 만들었습니다.");
                }
            }
            Err(_) => self.set_notice(hwnd, "차례를 새 문서로 만들 수 없습니다."),
        }
    }

    /// 차례 새로 고침 (the list at the caret) and 모든 차례 새로 고침: Jueony's and Hangul's 차례 fields.
    pub(super) fn refresh_body_contents(&self, hwnd: HWND, all: bool) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let result = self.preview.borrow_mut().refresh_contents_fields(all);
        match result {
            Ok(Some(count)) => self.story_changed(hwnd, format!("항목 {count}개로 차례를 새로 고쳤습니다.")),
            Ok(None) => self.set_notice(hwnd, if all {
                "새로 고칠 차례 필드가 없습니다. 차례 만들기에서 필드로 넣기를 고르세요."
            } else {
                "새로 고칠 차례 필드에 커서를 놓으세요."
            }),
            Err(_) => self.set_notice(hwnd, "차례를 새로 고치지 못했습니다."),
        }
    }

    /// The style to cite in: the document's, else the one chosen last.
    fn citation_style(&self) -> usize {
        self.preview.borrow().citation_style().unwrap_or_else(crate::citations::style)
    }

    /// Hangul's 인용 > 참고 문헌 추가하기: saves a new source and cites it at the caret.
    pub(super) fn add_citation(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let mut sources = crate::citations::load();
        let Some(source) = self.ask_story_tool(hwnd, || crate::citations_dialog::add_source(hwnd, sources.clone())) else { return };
        sources.push(source.clone());
        if !crate::citations::save(&sources) {
            self.set_notice(hwnd, "참고 문헌을 저장하지 못했습니다.");
        }
        self.cite(hwnd, &source);
    }

    /// Hangul's 인용 > 참고 문헌 관리: cites a source, or edits or removes sources. A change reaches
    /// the document's citations at once.
    pub(super) fn manage_citations(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let used = self.preview.borrow().cited_sources();
        let before = crate::citations::load();
        let chosen = self.ask_story_tool(hwnd, || crate::citations_dialog::manage_sources(hwnd, used));
        if crate::citations::load() != before {
            self.refresh_citations_in(hwnd, self.citation_style(), false);
        }
        if let Some(source) = chosen {
            self.cite(hwnd, &source);
        }
    }

    fn cite(&self, hwnd: HWND, source: &crate::citations::Source) {
        let style = self.citation_style();
        let result = self.preview.borrow_mut().insert_citation(source, style);
        match result {
            Ok(()) => {
                // A citation put before others takes its number from where it stands.
                let _ = self.preview.borrow_mut().refresh_citations(&crate::citations::load(), style);
                self.story_changed(hwnd, "참고 문헌을 인용했습니다.");
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 인용을 넣을 수 없습니다. 본문 문단이나 표 칸에 커서를 놓으세요."),
        }
    }

    /// 참고 문헌 목록: the sources the document cites (or every saved one) as a field at the caret.
    pub(super) fn insert_bibliography(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let saved = crate::citations::load();
        let style = self.citation_style();
        let result = self.preview.borrow_mut().insert_bibliography(&saved, style);
        match result {
            Ok(0) => self.set_notice(hwnd, "참고 문헌이 없습니다. 인용 > 참고 문헌 추가하기로 먼저 등록하세요."),
            Ok(count) => self.story_changed(hwnd, format!("참고 문헌 {count}개로 목록을 넣었습니다.")),
            Err(_) => self.set_notice(hwnd, "이 위치에는 목록을 넣을 수 없습니다. 본문 문단에 커서를 놓으세요."),
        }
    }

    /// 참고 문헌 새로 고침.
    pub(super) fn refresh_citations(&self, hwnd: HWND) {
        if self.story_input_ready(hwnd) {
            self.refresh_citations_in(hwnd, self.citation_style(), true);
        }
    }

    /// 참고 문헌 스타일: the document's citations and list follow it at once.
    pub(super) fn change_citation_style(&self, hwnd: HWND, style: usize) {
        crate::citations::set_style(style);
        let result = self.preview.borrow_mut().refresh_citations(&crate::citations::load(), style);
        let name = crate::citations::STYLES[style.min(crate::citations::STYLES.len() - 1)];
        match result {
            Ok(0) => self.set_notice(hwnd, format!("참고 문헌 스타일을 {name}(으)로 바꿨습니다.")),
            Ok(count) => self.story_changed(hwnd, format!("참고 문헌 스타일을 {name}(으)로 바꾸고 인용과 목록 {count}곳을 고쳤습니다.")),
            Err(_) => self.set_notice(hwnd, "문서의 인용과 목록을 새 스타일로 바꾸지 못했습니다."),
        }
    }

    fn refresh_citations_in(&self, hwnd: HWND, style: usize, asked: bool) {
        let result = self.preview.borrow_mut().refresh_citations(&crate::citations::load(), style);
        match result {
            Ok(0) if asked => self.set_notice(hwnd, "참고 문헌이 모두 최신입니다."),
            Ok(0) => {}
            Ok(count) => self.story_changed(hwnd, format!("인용과 참고 문헌 목록 {count}곳을 새로 고쳤습니다.")),
            Err(_) => self.set_notice(hwnd, "참고 문헌을 새로 고치지 못했습니다."),
        }
    }

    /// The document's property `name`, its times as this PC shows them.
    fn property(&self, name: &str) -> String {
        let value = self.preview.borrow().document_properties().into_iter().find(|(known, _)| known == name).map(|(_, value)| value).unwrap_or_default();
        crate::document_info::stored_time(&value).unwrap_or(value)
    }

    fn put_field(&self, hwnd: HWND, command: &str, shown: String, name: &str) {
        let shown: String = shown.trim().chars().map(|ch| if ch.is_control() { ' ' } else { ch }).take(1024).collect();
        if shown.is_empty() {
            return self.set_notice(hwnd, format!("문서에 {name} 정보가 아직 없습니다. 문서 정보에서 넣거나 문서를 저장한 뒤 다시 넣으세요."));
        }
        let spec = if command.starts_with("$F") || command.starts_with("$P") {
            FieldInputSpec::Path { command: command.to_owned(), shown: shown.clone() }
        } else {
            FieldInputSpec::Summary { command: command.to_owned(), shown: shown.clone() }
        };
        let result = self.preview.borrow_mut().insert_field_input(&spec, false);
        match result {
            Ok(()) => self.story_changed(hwnd, format!("{name}을(를) 넣었습니다.")),
            // Where a field cannot go (a table cell), its value goes in as text.
            Err(_) => self.put_parts(hwnd, &[ItemPart::Text(shown)], name),
        }
    }

    fn put_parts(&self, hwnd: HWND, parts: &[ItemPart], name: &str) {
        let result = self.preview.borrow_mut().put_story_items(parts);
        match result {
            Ok(()) => self.story_changed(hwnd, format!("{name}을(를) 넣었습니다.")),
            Err(_) => self.set_notice(hwnd, format!("이 위치에는 {name}을(를) 넣을 수 없습니다. 본문 문단이나 표 칸에 커서를 놓으세요.")),
        }
    }

    /// Hangul's 상용구 항목.
    pub(super) fn insert_item(&self, hwnd: HWND, item: Item) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let path = self.preview.borrow().file_path().map(std::path::Path::to_path_buf);
        let stored = |name: &str| (STORED_FIELDS.iter().find(|(known, _)| *known == name).map_or("", |(_, command)| *command), self.property(name));
        let author = || {
            let kept = self.property("지은이");
            if kept.trim().is_empty() {
                crate::field_input_dialog::user_info_values(crate::phrases::preference_text).into_iter()
                    .find(|(command, _)| command == "$UserName").map(|(_, name)| name).unwrap_or_default()
            } else {
                kept
            }
        };
        match item {
            Item::Page => self.put_parts(hwnd, &[ItemPart::Page], "현재 쪽 번호"),
            Item::Total => self.put_parts(hwnd, &[ItemPart::Total], "전체 쪽수"),
            Item::PageOfTotal => self.put_parts(hwnd, &[ItemPart::Page, ItemPart::Text(" / ".to_owned()), ItemPart::Total], "현재 쪽/전체 쪽수"),
            Item::Author => self.put_field(hwnd, "$author", author(), "지은이"),
            Item::Title => self.put_field(hwnd, "$title", self.property("제목"), "제목"),
            Item::LastSavedBy | Item::Created | Item::LastSaved => {
                let name = match item {
                    Item::LastSavedBy => "마지막 저장한 사람",
                    Item::Created => "만든 날짜",
                    _ => "마지막 저장한 날짜",
                };
                let (command, shown) = stored(name);
                self.put_field(hwnd, command, shown, name);
            }
            Item::LastPrinted => {
                let shown = self.property("마지막 인쇄한 날짜");
                if shown.is_empty() {
                    return self.set_notice(hwnd, "이 문서에는 인쇄한 날짜가 기록되어 있지 않습니다.");
                }
                self.put_parts(hwnd, &[ItemPart::Text(shown)], "마지막 인쇄한 날짜");
            }
            Item::FileName | Item::FilePath => {
                let Some(path) = path else { return self.set_notice(hwnd, "저장하지 않은 문서에는 파일 이름이 없습니다. 먼저 저장하세요.") };
                if item == Item::FileName {
                    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                    self.put_field(hwnd, crate::field_input_dialog::FILE_NAME_ONLY, name, "파일 이름");
                } else {
                    self.put_field(hwnd, crate::field_input_dialog::FILE_WITH_PATH, path.to_string_lossy().into_owned(), "파일 이름과 경로");
                }
            }
            Item::AuthorPageDate => {
                let today = crate::field_input_dialog::format_date(0, super::window_calendar_stamp::local_time().into());
                let parts = [ItemPart::Text(format!("{}  ", author())), ItemPart::Page, ItemPart::Text(format!("  {today}"))];
                self.put_parts(hwnd, &parts, "지은이, 현재 쪽, 날짜");
            }
        }
    }

    /// 문서 속성 삽입: any property of the document, its own ones included.
    pub(super) fn insert_document_property(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let path = self.preview.borrow().file_path().map(std::path::Path::to_path_buf);
        let mut properties = self.preview.borrow().document_properties();
        for (_, value) in &mut properties {
            if let Some(shown) = crate::document_info::stored_time(value) {
                *value = shown;
            }
        }
        let summaries = ["$title", "$subject", "$author", "$keyword", "$etc", "$date"];
        if let Some(path) = &path {
            properties.push(("파일 이름".to_owned(), path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()));
            properties.push(("파일 이름과 경로".to_owned(), path.to_string_lossy().into_owned()));
            properties.extend(crate::document_info::general_rows(Some(path.as_path()), false).into_iter()
                .filter(|(name, _)| matches!(*name, "종류" | "크기")).map(|(name, value)| (name.to_owned(), value)));
        }
        properties.push(("전체 쪽수".to_owned(), self.preview.borrow().page_count().unwrap_or(1).to_string()));
        let rows: Vec<String> = properties.iter().map(|(name, value)| {
            if value.trim().is_empty() { format!("{name}: (비어 있음)") } else { format!("{name}: {value}") }
        }).collect();
        let Some(row) = self.ask_story_tool(hwnd, || crate::roman_dialog::choose_item(hwnd, "문서 속성 삽입", &rows)) else { return };
        let Some((name, value)) = properties.get(row).cloned() else { return };
        let command = STORED_FIELDS.iter().find(|(known, _)| *known == name).map(|(_, command)| *command)
            .or_else(|| summaries.get(row).copied().filter(|_| ["제목", "주제", "지은이", "키워드", "기타", "날짜"].get(row) == Some(&name.as_str())))
            .or(match name.as_str() {
                "파일 이름" => Some(crate::field_input_dialog::FILE_NAME_ONLY),
                "파일 이름과 경로" => Some(crate::field_input_dialog::FILE_WITH_PATH),
                _ => None,
            });
        match command {
            Some(command) => self.put_field(hwnd, command, value, &name),
            None if name == "전체 쪽수" => self.put_parts(hwnd, &[ItemPart::Total], &name),
            None if value.trim().is_empty() => self.set_notice(hwnd, format!("{name} 속성이 비어 있습니다.")),
            None => {
                let value = value.trim().chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
                self.put_parts(hwnd, &[ItemPart::Text(value)], &name);
            }
        }
    }

    /// Hangul's 로마자로 바꾸기: 변환 설정 chosen over a look at the result.
    pub(super) fn romanize_body_selection(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let selected = self.preview.borrow().selected_body_range().filter(|(_, text)| crate::romanize::has_hangul(text));
        let Some((range, text)) = selected else {
            return self.set_notice(hwnd, "로마자로 바꿀 한글을 먼저 선택하세요.");
        };
        let Some(romanized) = self.ask_story_tool(hwnd, || crate::roman_dialog::convert(hwnd, &text)) else { return };
        let result = self.preview.borrow_mut().replace_body_range(range, &romanized);
        match result {
            Ok(()) => self.story_changed(hwnd, format!("{text} → {romanized}")),
            Err(_) => self.set_notice(hwnd, "선택한 글자는 로마자로 바꿀 수 없습니다."),
        }
    }

    /// Hangul's 로마자 등록: the user's words with their spelling and 변환 속성.
    pub(super) fn register_body_romanization(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let word = self.preview.borrow().selected_body_text().unwrap_or_default().trim().to_owned();
        let word = if crate::romanize::has_hangul(&word) && !word.contains(char::is_whitespace) { word } else { String::new() };
        self.ask_story_tool(hwnd, || {
            crate::roman_dialog::register(hwnd, &word);
            Some(())
        });
    }

    /// Hangul's 외래어 표기: spellings by the rules, the user's own kept ones first.
    pub(super) fn convert_body_loanword(&self, hwnd: HWND) {
        if !self.story_input_ready(hwnd) {
            return;
        }
        let selected = self.preview.borrow().selected_body_range().filter(|(_, text)| !text.trim().is_empty());
        let Some((range, text)) = selected else {
            return self.set_notice(hwnd, "한글 표기로 바꿀 외래어를 먼저 선택하세요.");
        };
        let key = text.trim().to_lowercase();
        let mut loanwords = crate::phrases::load_loanwords();
        let known = loanwords.iter().find(|entry| entry.short == key).map(|entry| entry.text.clone());
        let Some((spelling, keep)) = self.ask_story_tool(hwnd, || crate::roman_dialog::loanword(hwnd, text.trim(), known.as_deref())) else { return };
        if keep {
            crate::phrases::upsert(&mut loanwords, &key, &spelling);
            let _ = crate::phrases::save_loanwords(&loanwords);
        }
        let result = self.preview.borrow_mut().replace_body_range(range, &spelling);
        match result {
            Ok(()) => self.story_changed(hwnd, format!("{} → {spelling}", text.trim())),
            Err(_) => self.set_notice(hwnd, "선택한 글자는 바꿀 수 없습니다."),
        }
    }
}

fn browse_mode(by: &BrowseBy) -> u16 {
    match by {
        BrowseBy::Page => 0,
        BrowseBy::Section => 1,
        BrowseBy::Line => 2,
        BrowseBy::Style(_) => 3,
        BrowseBy::Code(_) => 4,
        BrowseBy::Bookmark => 5,
    }
}
