use super::*;

impl WindowState {
    /// Hangul's 필드 입력 (Ctrl+K,E): the dialog with the 누름틀, 사용자 정보, 문서 요약, 작성한 날짜
    /// and 파일 이름/경로 tabs; 넣기 puts the chosen field at the caret.
    pub(super) fn open_field_input(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.preview.borrow().can_insert_document() {
            return self.set_notice(hwnd, "필드는 본문의 캐럿 자리에 넣습니다. 블록을 풀고 본문에 캐럿을 두세요.");
        }
        let files = self.preview.borrow().file_path().map(|path| crate::field_input_dialog::FileNames {
            name: path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
        }).unwrap_or_default();
        self.file_prompt.set(true);
        let chosen = crate::field_input_dialog::choose_field(hwnd, super::window_calendar_stamp::local_time(), files);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((field, editable)) = chosen else { return };
        // Hangul 2024 (12-15): a 사용자 정보 or 문서 요약 field shows its item's value at once.
        let field = self.field_with_item_value(field);
        let click_here = matches!(field, jueony_editor_native::FieldInputSpec::ClickHere { .. });
        let result = self.preview.borrow_mut().insert_field_input(&field, editable);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                if click_here {
                    // As after 누름틀 넣기, the new field's value can be typed straight away.
                    self.edit_body_input_field(hwnd);
                }
            }
            Err(_) => self.set_notice(hwnd, "이 자리에는 필드를 넣을 수 없습니다."),
        }
    }

    /// Hangul's 누름틀 넣기: an empty field with a prompt at the caret, ready to fill in.
    pub(super) fn insert_body_input_field(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let result = self.preview.borrow_mut().insert_input_field("여기에 내용을 입력하세요.");
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "누름틀을 넣었습니다. 누름틀 바로 옆을 뺀 나머지 글자는 그대로 입력할 수 있습니다.");
                self.refresh_file_view(hwnd);
                // The caret sits in the new field, so its value can be typed straight away.
                self.edit_body_input_field(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "본문의 이 위치에는 누름틀을 넣을 수 없습니다. 선택을 풀고 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 양식 개체 menu: puts a 명령 단추 (0), 선택 상자 (1), 콤보 상자 (2), 라디오 단추 (3)
    /// or 입력 상자 (4) at the caret.
    pub(super) fn insert_body_form_object(&self, hwnd: HWND, kind: u8) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let name = ["명령 단추", "선택 상자", "콤보 상자", "라디오 단추", "입력 상자"][usize::from(kind.min(4))];
        let result = self.preview.borrow_mut().insert_form_object(kind);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{name}를 넣었습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, &format!("본문의 이 위치에는 {name}를 넣을 수 없습니다. 선택을 풀고 본문 문단에 커서를 놓으세요.")),
        }
    }

    /// Hangul's 입력 도우미 > 상용구: pick a saved phrase to put at the caret, or save one.
    pub(super) fn open_body_phrases(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let selection = self.preview.borrow().selected_body_text().unwrap_or_default();
        self.file_prompt.set(true);
        let chosen = crate::phrases_dialog::choose_phrase(hwnd, &selection);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(text) = chosen else { return };
        self.put_body_text(hwnd, &text.replace(['\r', '\n'], " "));
    }

    /// Alt+I, as in Hangul 2024: over a block it opens 글자 상용구 등록 for the block; otherwise the
    /// 준말 just before the caret becomes its saved 본말, and without a 준말 nothing happens.
    pub(super) fn expand_body_phrase(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let block = self.preview.borrow().selected_body_text().filter(|text| !text.trim().is_empty());
        if let Some(block) = block {
            return self.register_body_phrase(hwnd, &block);
        }
        let phrases = crate::phrases::load();
        let before = self.preview.borrow().text_before_caret();
        let Some((caret, before)) = before else { return };
        let Some((text, length)) = crate::phrases::expansion(&phrases, &before) else { return };
        let range = jueony_editor_native::TextRange { paragraph: caret.paragraph, bytes: caret.byte - length..caret.byte };
        let text = text.replace(['\r', '\n'], " ");
        let result = self.preview.borrow_mut().replace_body_range(range, &text);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에서는 상용구를 넣을 수 없습니다."),
        }
    }

    /// 글자 상용구 등록 (Alt+I over a block): saves the block under the 준말 typed in the dialog.
    fn register_body_phrase(&self, hwnd: HWND, block: &str) {
        self.file_prompt.set(true);
        let chosen = crate::phrase_register_dialog::register(hwnd, block);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((short, text)) = chosen else { return };
        let mut phrases = crate::phrases::load();
        crate::phrases::upsert(&mut phrases, &short, &text);
        if !crate::phrases::save(&phrases) {
            self.set_notice(hwnd, "상용구를 저장하지 못했습니다.");
        }
    }

    /// Shift+Alt+F10, as in Hangul 2024: the hexadecimal code before the caret becomes its
    /// character (also 한중일 통합 확장 한자-B, U+20000–U+2A6DF), or the character there its code.
    pub(super) fn swap_character_code(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let before = self.preview.borrow().text_before_body_caret();
        let Some((caret, before)) = before else { return };
        let Some(swap) = crate::char_code::code_swap(&before) else { return };
        let range = jueony_editor_native::TextRange { paragraph: caret.paragraph, bytes: swap.start..caret.byte };
        let result = self.preview.borrow_mut().replace_body_range(range, &swap.text);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에서는 코드 값을 바꿀 수 없습니다."),
        }
    }

    /// 빠른 교정: after a typed space, a word in the correction list becomes its 맞는 말.
    pub(super) fn apply_quick_correct(&self, hwnd: HWND) {
        if !crate::phrases::quick_correct_enabled() {
            return;
        }
        let Some((caret, before)) = self.preview.borrow().text_before_caret() else { return };
        let Some(word_end) = before.strip_suffix(' ').map(str::len) else { return };
        let corrections = crate::phrases::load_corrections();
        let Some((fix, length)) = crate::phrases::correction(&corrections, &before[..word_end]) else { return };
        let range = jueony_editor_native::TextRange { paragraph: caret.paragraph, bytes: word_end - length..word_end };
        let fix = fix.to_owned();
        let result = self.preview.borrow_mut().replace_before_caret(range, &fix);
        if result.is_ok() {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            invalidate(hwnd);
            if crate::phrases::quick_correct_sound() {
                #[link(name = "user32")]
                unsafe extern "system" { fn MessageBeep(kind: u32) -> i32; }
                let _ = unsafe { MessageBeep(0) };
            }
        }
    }

    /// Hangul's 색인 > 색인 표시: marks the selected (or typed) word for the index.
    pub(super) fn mark_index_word(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let word = self.preview.borrow().selected_body_text().unwrap_or_default();
        self.file_prompt.set(true);
        let mark = crate::index_dialog::choose_mark(hwnd, word.trim());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((word, group)) = mark else { return };
        crate::index_dialog::add_mark(word.clone(), group);
        self.set_notice(hwnd, &format!("'{word}'을(를) 색인에 표시했습니다."));
    }

    /// Hangul's 색인 > 색인 만들기: the marked words with their pages, at the caret.
    pub(super) fn make_index(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let marks = crate::index_dialog::marks();
        if marks.is_empty() {
            let text: Vec<u16> = "색인을 만들어 줄 색인 표시가 없습니다.".encode_utf16().chain([0]).collect();
            let title: Vec<u16> = "색인 만들기".encode_utf16().chain([0]).collect();
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    Some(hwnd), windows::core::PCWSTR(text.as_ptr()), windows::core::PCWSTR(title.as_ptr()),
                    windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
                )
            };
            return;
        }
        let lines = {
            let preview = self.preview.borrow();
            crate::index_dialog::lines(&marks, |word| {
                let mut pages: Vec<u32> = preview.body_search_hits(word).map(|(hits, _)| hits.iter().map(|hit| hit.page).collect()).unwrap_or_default();
                pages.sort_unstable();
                pages.dedup();
                pages
            })
        };
        let result = self.preview.borrow_mut().insert_lines(&lines);
        match result {
            Ok(count) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("낱말 {count}개로 색인을 만들었습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 색인을 넣을 수 없습니다. 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 인용 > 참고 문헌 추가하기: saves a new source and cites it at the caret.
    pub(super) fn add_citation(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let mut sources = crate::citations::load();
        self.file_prompt.set(true);
        let added = crate::citations_dialog::add_source(hwnd, sources.clone());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(source) = added else { return };
        sources.push(source.clone());
        if !crate::citations::save(&sources) {
            self.set_notice(hwnd, "참고 문헌을 저장하지 못했습니다.");
        }
        self.put_body_text(hwnd, &crate::citations::citation(&source, sources.len(), crate::citations::style()));
    }

    /// Hangul's 인용 > 참고 문헌 관리: cite a saved source at the caret, or remove sources.
    pub(super) fn manage_citations(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::citations_dialog::manage_sources(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(source) = chosen else { return };
        let number = crate::citations::load().iter().position(|other| other.tag == source.tag).map_or(1, |index| index + 1);
        self.put_body_text(hwnd, &crate::citations::citation(&source, number, crate::citations::style()));
    }

    /// 참고 문헌 목록: every saved source as a line in the current style, at the caret.
    pub(super) fn insert_bibliography(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let sources = crate::citations::load();
        if sources.is_empty() {
            return self.set_notice(hwnd, "참고 문헌이 없습니다. 인용 > 참고 문헌 추가하기로 먼저 등록하세요.");
        }
        let style = crate::citations::style();
        let lines: Vec<String> = sources.iter().enumerate().map(|(index, source)| crate::citations::entry(source, index + 1, style)).collect();
        let result = self.preview.borrow_mut().insert_lines(&lines);
        match result {
            Ok(count) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("참고 문헌 {count}개로 목록을 넣었습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 목록을 넣을 수 없습니다. 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 상호 참조: puts a reference field to a 표, 그림, 수식, 각주, 미주, 개요 heading or
    /// 책갈피 at the caret, as one undo step.
    pub(super) fn insert_cross_reference(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let targets = self.preview.borrow().reference_targets();
        self.file_prompt.set(true);
        let load = |path: &std::path::Path| self.reference_targets_in_file(path);
        let folder = self.preview.borrow().file_path().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
        let chosen = crate::cross_reference_dialog::choose_reference(hwnd, targets, folder.as_deref(), &load);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(reference) = chosen else { return };
        let result = self.preview.borrow_mut().insert_cross_reference(&reference);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 상호 참조를 넣을 수 없습니다. 본문 문단이나 표 칸, 글상자에 커서를 놓으세요."),
        }
    }

    /// What another Hangul file offers 상호 참조's 파일, read without opening it.
    fn reference_targets_in_file(&self, path: &std::path::Path) -> std::result::Result<Vec<Vec<crate::cross_reference_dialog::Target>>, String> {
        self.preview.try_borrow().map_err(|_| "지금은 다른 문서를 읽을 수 없습니다.".to_owned())?.reference_targets_in_file(path)
    }

    /// Hangul 2024 (12-16): printing, 미리 보기 and a PDF show every 상호 참조 as its target is
    /// now, as one undo step.
    pub(super) fn refresh_cross_references(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let changed = self.preview.borrow_mut().refresh_cross_references();
        if changed {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }

    /// Hangul's 제목 차례 > 차례 만들기: lists the outline paragraphs with their pages at the caret.
    pub(super) fn make_body_contents(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let choice = crate::contents_dialog::choose_contents(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        let entries = self.gather_contents(choice);
        if entries.is_empty() {
            return self.set_notice(hwnd, if choice.objects == [false; 3] {
                "차례로 모을 제목이 없습니다. 제목 문단에 개요 수준을 정하거나 제목 차례 표시를 넣으세요."
            } else {
                "차례로 모을 제목이나 표·그림·수식이 없습니다."
            });
        }
        let result = self.preview.borrow_mut().insert_contents(&entries, choice.leader);
        match result {
            Ok(count) => {
                remember_contents(choice, &entries);
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("항목 {count}개로 차례를 만들었습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 차례를 넣을 수 없습니다. 본문 문단에 커서를 놓으세요."),
        }
    }

    fn gather_contents(&self, choice: crate::contents_dialog::Choice) -> Vec<(u8, String, u32)> {
        let preview = self.preview.borrow();
        let mut entries = if choice.levels.is_some() || choice.codes { preview.contents_entries(choice.levels, choice.codes) } else { Vec::new() };
        for kind in 0..3 {
            if choice.objects[kind] {
                entries.extend(preview.object_contents_entries(kind));
            }
        }
        entries
    }

    /// 차례 새로 고침: the list made last is gathered again where it stands.
    pub(super) fn refresh_body_contents(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some((choice, old)) = LAST_CONTENTS.with(|last| last.borrow().clone()) else {
            return self.set_notice(hwnd, "새로 고칠 차례가 없습니다. 차례 만들기로 먼저 차례를 만드세요.");
        };
        let entries = self.gather_contents(choice);
        if entries.is_empty() {
            return self.set_notice(hwnd, "차례로 모을 제목이 없어 그대로 두었습니다.");
        }
        let result = self.preview.borrow_mut().refresh_contents(&old, &entries, choice.leader);
        match result {
            Ok(Some(count)) => {
                remember_contents(choice, &entries);
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("항목 {count}개로 차례를 새로 고쳤습니다."));
                self.refresh_file_view(hwnd);
            }
            Ok(None) => self.set_notice(hwnd, "만든 차례를 고친 뒤에는 새로 고칠 수 없습니다. 차례 만들기를 다시 실행하세요."),
            Err(_) => self.set_notice(hwnd, "차례를 새로 고치지 못했습니다."),
        }
    }

    /// 사용자 정보 fields of the document in front showing 환경 설정's 사용자 정보 after it changed
    /// (in this window's 환경 설정 or another Jueony window's), as one undo step.
    pub(super) fn catch_up_user_info(&self, hwnd: HWND) {
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let shown = || crate::field_input_dialog::user_info_values(crate::phrases::preference_text);
        if matches!(preview.catch_up_user_info(shown), Ok(true)) {
            self.sync_active_tsf(&mut preview);
            drop(preview);
            self.set_notice(hwnd, "사용자 정보 필드에 바뀐 사용자 정보를 보였습니다.");
            super::invalidate(hwnd);
        }
    }

    /// `field` showing what Hangul 2024 shows in it: 환경 설정's 사용자 정보 or the document's 문서 요약.
    fn field_with_item_value(&self, field: jueony_editor_native::FieldInputSpec) -> jueony_editor_native::FieldInputSpec {
        let summary = self.preview.borrow().document_summary().map(|(values, _)| values);
        crate::field_input_dialog::with_item_value(field, crate::phrases::preference_text, summary.as_ref())
    }

    /// 제목 차례 표시 (`hide` false) or 차례 숨기기 (true) at the caret.
    pub(super) fn mark_body_contents(&self, hwnd: HWND, hide: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let result = self.preview.borrow_mut().mark_contents(hide);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, if hide {
                    "이 문단을 차례에서 숨겼습니다."
                } else {
                    "제목 차례 표시를 넣었습니다. 차례 만들기에서 차례 코드로 모으기를 고르세요."
                });
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 표시를 넣을 수 없습니다. 블록을 풀고 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 개인 정보 바꾸기 > 찾아서 바꾸기: the dialog stays open and its buttons act here.
    pub(super) fn open_privacy_replace(&self, hwnd: HWND) {
        use crate::privacy_dialog::{Action, Request};
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let act = |request: &Request| -> String {
            let found = self.preview.borrow().privacy_ranges(&request.kinds, request.other.as_deref());
            if found.is_empty() {
                return "찾는 개인 정보가 문서에 없습니다.".to_owned();
            }
            let message = match request.action {
                Action::ReplaceAll => match self.preview.borrow_mut().mask_ranges(&found, request.mask, false) {
                    Ok(count) => format!("{count}개를 바꿨습니다."),
                    Err(_) => "바꿀 수 없는 위치가 있어 바꾸지 않았습니다.".to_owned(),
                },
                Action::Replace => {
                    // The selected match is masked; otherwise the next one is found first.
                    let selected = self.preview.borrow().selected_body_range().map(|(range, _)| range);
                    match selected.filter(|range| found.contains(range)) {
                        Some(range) => match self.preview.borrow_mut().mask_ranges(&[range], request.mask, false) {
                            Ok(_) => "1개를 바꿨습니다. 다시 누르면 다음 것을 찾습니다.".to_owned(),
                            Err(_) => "이 위치는 바꿀 수 없습니다.".to_owned(),
                        },
                        None => {
                            let next = self.preview.borrow().next_found(&found);
                            if let Some(next) = next {
                                self.preview.borrow_mut().select_found_range(&next);
                            }
                            format!("{}개 가운데 하나를 찾았습니다. 바꾸기를 누르면 바뀝니다.", found.len())
                        }
                    }
                }
                Action::Find => {
                    let next = self.preview.borrow().next_found(&found);
                    if let Some(next) = next {
                        self.preview.borrow_mut().select_found_range(&next);
                    }
                    format!("{}개 가운데 하나를 찾았습니다.", found.len())
                }
            };
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            invalidate(hwnd);
            message
        };
        self.file_prompt.set(true);
        crate::privacy_dialog::run_privacy(hwnd, false, &act);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// Hangul's 개인 정보 바꾸기 > 바로 바꾸기: masks the selection with asterisks.
    pub(super) fn privacy_replace_now(&self, hwnd: HWND) {
        let Some((range, _)) = self.preview.borrow().selected_body_range() else {
            return self.set_notice(hwnd, "바꿀 개인 정보를 먼저 선택하세요.");
        };
        let result = self.preview.borrow_mut().mask_ranges(&[range], '*', false);
        match result {
            Ok(_) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "선택한 개인 정보를 *로 바꿨습니다.");
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "선택한 글자는 바꿀 수 없습니다."),
        }
    }

    /// Hangul's 개인 정보 찾아서 보호: like 찾아서 바꾸기, but the first 보호하기 sets a password and
    /// the hidden details are kept so 보호 해제 can put them back.
    pub(super) fn open_privacy_protect(&self, hwnd: HWND) {
        use crate::privacy_dialog::{Action, Request};
        use crate::privacy_password::{Mode, ask};
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let act = |request: &Request| -> String {
            let found = self.preview.borrow().privacy_ranges(&request.kinds, request.other.as_deref());
            if found.is_empty() {
                return "찾는 개인 정보가 문서에 없습니다.".to_owned();
            }
            let targets: Vec<jueony_editor_native::TextRange> = match request.action {
                Action::Find => {
                    let next = self.preview.borrow().next_found(&found);
                    if let Some(next) = next {
                        self.preview.borrow_mut().select_found_range(&next);
                    }
                    invalidate(hwnd);
                    return format!("{}개 가운데 하나를 찾았습니다.", found.len());
                }
                Action::ReplaceAll => found.clone(),
                Action::Replace => {
                    let selected = self.preview.borrow().selected_body_range().map(|(range, _)| range);
                    match selected.filter(|range| found.contains(range)) {
                        Some(range) => vec![range],
                        None => {
                            let next = self.preview.borrow().next_found(&found);
                            if let Some(next) = next {
                                self.preview.borrow_mut().select_found_range(&next);
                            }
                            invalidate(hwnd);
                            return format!("{}개 가운데 하나를 찾았습니다.", found.len());
                        }
                    }
                }
            };
            if crate::privacy::protection(|protection| protection.password.is_none()) {
                let Some(values) = ask(request.window, Mode::Set) else { return "암호를 설정해야 개인 정보를 보호할 수 있습니다.".to_owned() };
                crate::privacy::protection(|protection| protection.password = Some(values[0].clone()));
            }
            // Each detail's place among the same mask text, counted before anything changes.
            let mut records = Vec::new();
            for range in &targets {
                let Some(original) = self.preview.borrow().range_text(range) else { continue };
                // Protection masks every character, as Hangul does.
                let masked: String = original.chars().map(|_| request.mask).collect();
                let key = |range: &jueony_editor_native::TextRange| (range.paragraph.section, range.paragraph.index, range.bytes.start);
                let before = self.preview.borrow().body_search_hits(&masked)
                    .map_or(0, |(hits, _)| hits.iter().filter(|hit| key(&hit.range) < key(range)).count());
                let earlier = records.iter().filter(|(text, _, _): &&(String, usize, String)| *text == masked).count();
                records.push((masked, before + earlier, original));
            }
            let result = self.preview.borrow_mut().mask_ranges(&targets, request.mask, true);
            let message = match result {
                Ok(count) => {
                    crate::privacy::protection(|protection| {
                        for (masked, index, original) in records {
                            protection.add(&masked, index, original);
                        }
                    });
                    // Hangul reports the result in a message box over the dialog.
                    let text: Vec<u16> = format!("개인 정보 보호하기를 {count}번 했습니다.").encode_utf16().chain([0]).collect();
                    let title: Vec<u16> = "개인 정보 보호하기".encode_utf16().chain([0]).collect();
                    unsafe {
                        windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                            Some(request.window), windows::core::PCWSTR(text.as_ptr()), windows::core::PCWSTR(title.as_ptr()),
                            windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
                        )
                    };
                    format!("{count}개를 보호했습니다.")
                }
                Err(_) => "보호할 수 없는 위치가 있어 보호하지 않았습니다.".to_owned(),
            };
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            invalidate(hwnd);
            message
        };
        self.file_prompt.set(true);
        crate::privacy_dialog::run_privacy(hwnd, true, &act);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// Hangul's 개인 정보 보호 해제: with the password, every protected detail comes back.
    pub(super) fn release_privacy(&self, hwnd: HWND) {
        if self.file_prompt.get() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if crate::privacy::protection(|protection| protection.is_empty()) {
            return self.set_notice(hwnd, "보호한 개인 정보가 없습니다.");
        }
        self.file_prompt.set(true);
        let typed = crate::privacy_password::ask(hwnd, crate::privacy_password::Mode::Release);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(typed) = typed else { return };
        if crate::privacy::protection(|protection| protection.password.as_deref() != Some(typed[0].as_str())) {
            return self.set_notice(hwnd, "암호가 맞지 않습니다.");
        }
        let records = crate::privacy::protection(crate::privacy::Protection::take);
        let (mut restored, mut missing) = (0, 0);
        for (masked, originals) in records {
            for original in originals {
                let hit = self.preview.borrow().body_search_hits(&masked).and_then(|(hits, _)| hits.into_iter().next());
                let result = hit.map(|hit| self.preview.borrow_mut().replace_body_range(hit.range, &original));
                match result {
                    Some(Ok(())) => restored += 1,
                    _ => missing += 1,
                }
            }
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        let notice = if missing == 0 { format!("개인 정보 {restored}개의 보호를 해제했습니다.") } else { format!("{restored}개를 되돌렸고, 문서에서 찾지 못한 {missing}개는 되돌리지 못했습니다.") };
        self.set_notice(hwnd, notice);
    }

    /// Hangul's 개인 정보 보호 암호 변경.
    pub(super) fn change_privacy_password(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        if crate::privacy::protection(|protection| protection.password.is_none()) {
            return self.set_notice(hwnd, "설정한 개인 정보 보호 암호가 없습니다.");
        }
        self.file_prompt.set(true);
        let typed = crate::privacy_password::ask(hwnd, crate::privacy_password::Mode::Change);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(typed) = typed else { return };
        let changed = crate::privacy::protection(|protection| {
            let matches = protection.password.as_deref() == Some(typed[0].as_str());
            if matches {
                protection.password = Some(typed[1].clone());
            }
            matches
        });
        self.set_notice(hwnd, if changed { "개인 정보 보호 암호를 바꿨습니다." } else { "현재 암호가 맞지 않습니다." });
    }

    /// 낱말 사전: looks the selected word (or the one before the caret) up in 표준국어대사전.
    pub(super) fn open_word_dictionary(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let selected = self.preview.borrow().selected_body_text();
        let word = selected.or_else(|| {
            let before = self.preview.borrow().text_before_caret().map(|(_, text)| text)?;
            before.split_whitespace().last().map(str::to_owned)
        }).unwrap_or_default();
        self.file_prompt.set(true);
        let chosen = crate::dictionary_dialog::ask_word(hwnd, word.trim());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(chosen) = chosen else { return };
        if !super::window_google_account::launch_default_browser(hwnd, &crate::dictionary_dialog::lookup_url(&chosen)) {
            self.set_notice(hwnd, "브라우저를 열 수 없습니다.");
        }
    }

    /// Hangul's 라벨 문서 만들기: a new tab laid out as the chosen label sheet.
    pub(super) fn make_label_document(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        let choice = crate::label_dialog::choose_sheet(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        if !self.create_document_tab(hwnd, None) {
            return;
        }
        let length = |mm: f32| jueony_editor_native::PageLength((mm * 7200.0 / 25.4).round() as u32);
        let sheet = choice.sheet;
        let (width, height) = sheet.label_size();
        let result = self.preview.borrow_mut().build_label_sheet(
            (length(sheet.side), length(sheet.top)), sheet.columns, sheet.rows, (length(width), length(height)), choice.pages,
        );
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "라벨 문서를 만들 수 없습니다."),
        }
        invalidate(hwnd);
    }

    /// Hangul's 원고지: a new tab ruled as the chosen manuscript sheet.
    pub(super) fn make_manuscript_document(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        let choice = crate::manuscript_dialog::choose_sheet(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((sheet, fill)) = choice else { return };
        // 현재 문서에서 내용을 가져다 채움: the text of the document shown now.
        let text = if fill { self.preview.borrow().body_plain_text() } else { None };
        if !self.create_document_tab(hwnd, None) {
            return;
        }
        let length = |mm: f32| jueony_editor_native::PageLength((mm * 7200.0 / 25.4).round() as u32);
        let result = self.preview.borrow_mut().build_manuscript(
            (length(sheet.paper.0), length(sheet.paper.1)), sheet.columns, sheet.rows, sheet.color,
        );
        match result {
            Ok(()) => {
                if let Some(text) = text {
                    self.preview.borrow_mut().apply_paste_choice(&text);
                }
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "원고지를 만들 수 없습니다."),
        }
        invalidate(hwnd);
    }

    /// Hangul's 라벨 새 쪽 추가하기: another page of labels below the caret's label table.
    pub(super) fn add_label_page(&self, hwnd: HWND) {
        let added = self.preview.borrow_mut().add_label_page();
        match added {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                invalidate(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "라벨 문서의 표 안에 커서를 놓으세요."),
        }
    }

    /// Hangul's 도형 gallery: 가로 글상자 (0) or 직사각형 (1) at the caret.
    pub(super) fn insert_body_shape(&self, hwnd: HWND, kind: u8) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // Hangul types into a new 글상자 straight away; Jueony asks for its first text, after
        // which the box is edited in place with F2.
        let text = if matches!(kind, 0 | 7) {
            self.file_prompt.set(true);
            let title = if kind == 7 { "세로 글상자" } else { "가로 글상자" };
            let typed = crate::story_dialog::edit_single_line(hwnd, title, "글상자에 넣을 내용", "");
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            match typed {
                Ok(Some(text)) if !text.trim().is_empty() => text,
                _ => return,
            }
        } else {
            String::new()
        };
        let result = self.preview.borrow_mut().insert_shape(kind, &text);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                invalidate(hwnd);
                if kind == 8 {
                    self.set_notice(hwnd, "문단 띠를 넣었습니다.");
                }
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 도형을 넣을 수 없습니다."),
        }
    }

    /// Hangul's 교정 부호: marks the selected text with proofreading mark `kind` (see the engine list).
    pub(super) fn insert_proof_mark(&self, hwnd: HWND, kind: u8) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let at_caret = |kind: u8| matches!(kind, 9..=13);
        if !at_caret(kind) && self.preview.borrow().selected_body_range().is_none() {
            return self.set_notice(hwnd, "교정 부호를 넣을 글자를 먼저 한 문단 안에서 선택하세요.");
        }
        // Marks with wording open Hangul's 교정 부호 dialog for 내용 입력, as Hangul does.
        let (kind, text) = if kind == 20 {
            self.file_prompt.set(true);
            let address = crate::story_dialog::edit_single_line(hwnd, "자료 연결", "연결할 문서 경로나 웹·전자 우편 주소", "");
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            match address {
                Ok(Some(address)) if !address.trim().is_empty() => (kind, address.trim().to_owned()),
                _ => return,
            }
        } else if crate::proof_mark_dialog::needs_text(kind) || matches!(kind, 18 | 19) {
            let selection = self.preview.borrow().selected_body_range().is_some();
            self.file_prompt.set(true);
            let chosen = crate::proof_mark_dialog::choose_mark(hwnd, selection, Some(kind));
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            match chosen {
                Some(chosen) => chosen,
                None => return,
            }
        } else {
            (kind, String::new())
        };
        if !at_caret(kind) && self.preview.borrow().selected_body_range().is_none() {
            return self.set_notice(hwnd, "교정 부호를 넣을 글자를 먼저 한 문단 안에서 선택하세요.");
        }
        let text = if matches!(kind, 16 | 17) {
            let second = self.preview.borrow().proof_mark_second_part(kind);
            let Some(second) = second else {
                return self.set_notice(hwnd, if kind == 16 {
                    "서로 자리를 바꿀 두 낱말을 함께 선택하세요."
                } else {
                    "서로 바꿀 두 줄을 함께 선택하세요."
                });
            };
            second.to_string()
        } else {
            text
        };
        let result = self.preview.borrow_mut().insert_proof_mark(kind, &text);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                invalidate(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 글자에는 교정 부호를 넣을 수 없습니다."),
        }
    }

    /// 편집 화면 나누기: the wheel over a pane other than the first scrolls only that pane.
    pub(super) fn wheel_split_pane(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        if crate::render::split().mode == 0 {
            return false;
        }
        let mut point = windows::Win32::Foundation::POINT { x: (lparam.0 & 0xFFFF) as i16 as i32, y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) };
        let Some(pane) = crate::render::split_pane_at(point.x, point.y) else { return false };
        let notches = f32::from((wparam.0 >> 16) as u16 as i16) / 120.0;
        crate::render::scroll_split_pane(pane, -notches * 48.0);
        invalidate(hwnd);
        true
    }

    /// Hangul's 편집 화면 나누기 menu: 0 나누지 않음, 1 가로로, 2 세로로, 3 가로 세로.
    pub(super) fn set_edit_split(&self, hwnd: HWND, mode: u8) {
        crate::render::set_split_mode(mode);
        invalidate(hwnd);
    }

    /// Hangul's 빠른 교정 내용 (Shift+F8).
    pub(super) fn open_quick_corrections(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        crate::phrases_dialog::edit_corrections(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    /// Puts `text` over the selection or at the caret.
    fn put_body_text(&self, hwnd: HWND, text: &str) {
        let target = self.preview.borrow().selected_body_range().map(|(range, _)| range)
            .or_else(|| self.preview.borrow().text_before_caret().map(|(caret, _)| jueony_editor_native::TextRange { paragraph: caret.paragraph, bytes: caret.byte..caret.byte }));
        let Some(range) = target else { return self.set_notice(hwnd, "본문에 커서를 놓은 뒤 상용구를 넣으세요.") };
        let result = self.preview.borrow_mut().replace_body_range(range, text);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에서는 상용구를 넣을 수 없습니다."),
        }
    }

    /// Hangul's 입력 도우미 > 로마자로 바꾸기: the selected Hangul in the Revised Romanization.
    pub(super) fn romanize_body_selection(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some((range, text)) = self.preview.borrow().selected_body_range().filter(|(_, text)| crate::romanize::has_hangul(text)) else {
            return self.set_notice(hwnd, "로마자로 바꿀 한글을 먼저 선택하세요.");
        };
        let romanized = crate::romanize::romanize_registered(&text, &crate::phrases::load_romans());
        let result = self.preview.borrow_mut().replace_body_range(range, &romanized);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{text} → {romanized}"));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "선택한 글자는 로마자로 바꿀 수 없습니다."),
        }
    }

    /// Hangul's 변경 내용 표시 설정: keeps how tracked changes should be marked.
    pub(super) fn open_track_display(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::track_display_dialog::choose_display(hwnd, crate::phrases::load_track_display());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(display) = chosen else { return };
        if crate::phrases::save_track_display(display) {
            self.set_notice(hwnd, "변경 내용 표시 설정을 저장했습니다.");
            invalidate(hwnd);
        } else {
            self.set_notice(hwnd, "변경 내용 표시 설정을 저장하지 못했습니다.");
        }
    }

    /// Hangul's 덧말 넣기: the selected text (or what is typed as 본말) with its 덧말 over or
    /// under it, in place of the selection as one undo step. With the caret right before a
    /// 덧말 and nothing selected it opens 덧말 편집 (Hangul's 덧말 고치기) for it instead.
    pub(super) fn insert_body_ruby(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let existing = self.preview.borrow().ruby_at_caret();
        let initial = existing.clone().unwrap_or_else(|| jueony_editor_native::BodyRuby {
            main: self.preview.borrow().ruby_main_text().unwrap_or_default().trim().to_owned(),
            ruby: String::new(),
            below: false,
            style: 0,
        });
        let styles = self.preview.borrow().ruby_styles();
        self.file_prompt.set(true);
        let chosen = crate::ruby_dialog::choose(hwnd, initial, existing.is_some(), &styles);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = chosen else { return };
        let result = match (&choice, existing.is_some()) {
            (crate::ruby_dialog::RubyChoice::Put(ruby), false) => self.preview.borrow_mut().insert_ruby(ruby),
            (crate::ruby_dialog::RubyChoice::Put(ruby), true) => self.preview.borrow_mut().change_ruby(Some(ruby)),
            (crate::ruby_dialog::RubyChoice::Remove, _) => self.preview.borrow_mut().change_ruby(None),
        };
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 덧말을 넣을 수 없습니다. 본문 문단이나 표 칸의 한 줄 안에서 선택하거나 커서를 놓으세요."),
        }
    }

    /// 빠른 메뉴의 덧말 고치기 (`true`) and 덧말 지우기: the 덧말 beside the caret. 지우기 keeps the
    /// 본말 as text, as Hangul's does.
    pub(super) fn change_ruby_beside_caret(&self, hwnd: HWND, edit: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().ruby_at_caret().is_none() {
            return self.set_notice(hwnd, "커서 바로 앞이나 뒤에 덧말이 없습니다.");
        }
        if edit {
            return self.insert_body_ruby(hwnd);
        }
        let result = self.preview.borrow_mut().change_ruby(None);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 덧말은 지울 수 없습니다."),
        }
    }

    /// 두 번 누르기 on a 덧말 opens 덧말 고치기 for it, as in Hangul; false when none is there.
    /// A 덧말 in a table cell opens it the same way (12-16).
    pub(super) fn double_click_ruby(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let placed = self.with_pointer(hwnd, lparam, |preview, x, y| {
            if let Some(at) = preview.ruby_at_point(x, y) {
                return preview.place_caret_beside_ruby(at, false).then_some(());
            }
            let at = preview.cell_ruby_at_point(x, y)?;
            preview.place_cell_caret_beside_ruby(at, false).then_some(())
        });
        if placed.is_none() {
            return false;
        }
        self.cancel_text_drag(hwnd);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        // After the click's own message, so the pointer is released before the dialog opens.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(MenuCommand::EditRuby as usize), LPARAM(0),
            )
        };
        true
    }

    /// 고치기 (Ctrl+N,K, 편집 > 고치기), as Hangul 2024: the chosen object's properties, the
    /// table holding the caret, or else the control right at the caret or the nearest one before
    /// it. Nothing happens when there is none, as in Hangul (12-14, `ModifyCtrl` in a private
    /// instance: no window, no message).
    pub(super) fn modify_control(&self, hwnd: HWND) {
        use jueony_editor_native::ModifyKind as Kind;
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // A 숨은 설명 right at the caret in a table cell or a cell of a table inside one, at the end
        // of a chosen merged cell or at the caret of a chosen text box opens its editing screen, as
        // in the body (12-17: Hangul puts comments in all of these).
        let comment = self.preview.try_borrow().ok().and_then(|preview| preview.hidden_comment_at_caret());
        if let Some(comment) = comment {
            if !self.open_hidden_comment_screen_at(hwnd, comment) {
                self.set_notice(hwnd, "이 숨은 설명의 편집 화면을 열 수 없습니다.");
            }
            return;
        }
        if let Some(command) = self.object_properties_command(hwnd) {
            return self.run_file_command(hwnd, command);
        }
        // Right after a 글자 겹치기 in a cell of a table inside a table cell, or with a merged
        // cell chosen whose text ends with one, 고치기 opens that one (12-17).
        let table_overlap = self.preview.try_borrow().ok().and_then(|preview| {
            preview.nested_cell_char_overlap().map(|(_, _, data)| data).or_else(|| preview.merged_cell_char_overlap().map(|(_, _, data)| data))
        });
        if let Some(jueony_editor_native::ModifyData::CharOverlap { chars, shape, size, inside }) = table_overlap {
            self.file_prompt.set(true);
            let chosen = crate::overlap_dialog::edit_overlap(hwnd, &chars, shape, size, inside);
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let Some(choice) = chosen else { return };
            let result = self.preview.borrow_mut().change_table_char_overlap(Some((choice.chars.as_str(), choice.shape, choice.size, choice.inside)));
            match result {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Err(_) => self.set_notice(hwnd, "이 글자 겹치기는 고칠 수 없습니다."),
            }
            return;
        }
        let in_table = self.preview.try_borrow().is_ok_and(|preview| {
            preview.boxed_table().is_some() || preview.cell_has_focus() || preview.cell_view_active()
        });
        if in_table {
            // Hangul 2024 (12-14) opens 계산식 from a cell holding a 계산식, at its start or after it,
            // with the field's formula, 형식 and 쉼표 (12-15). A stored formula cell chosen by a
            // click, without a caret, keeps the stored formula editor.
            let (formula, stored) = self.preview.try_borrow().map_or((false, false), |preview| {
                (preview.caret_cell_formula().flatten().is_some(), preview.caret_cell_holds_formula())
            });
            let command = if formula {
                MenuCommand::TableFormula
            } else if stored {
                MenuCommand::EditStoredTableFormula
            } else {
                MenuCommand::TableProperties
            };
            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
            return;
        }
        let target = self.preview.try_borrow().ok().and_then(|preview| preview.modify_target());
        let Some(target) = target else { return };
        let command = match target.kind {
            Kind::Ruby => {
                let placed = self.preview.borrow_mut().place_caret_beside_ruby(target.at, false);
                if placed {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    invalidate(hwnd);
                    self.insert_body_ruby(hwnd);
                }
                return;
            }
            Kind::Footnote | Kind::Endnote => {
                let placed = self.preview.borrow_mut().place_body_caret(target.at);
                if placed {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    invalidate(hwnd);
                    let kind = if target.kind == Kind::Footnote { BodyNoteKind::Footnote } else { BodyNoteKind::Endnote };
                    self.edit_body_note(hwnd, kind);
                }
                return;
            }
            Kind::Table | Kind::Picture | Kind::Equation | Kind::Shape => {
                let chosen = self.preview.borrow_mut().choose_object_for_modify(target);
                invalidate(hwnd);
                if chosen && target.kind == Kind::Table {
                    MenuCommand::TableProperties
                } else if let Some(command) = chosen.then(|| self.object_properties_command(hwnd)).flatten() {
                    return self.run_file_command(hwnd, command);
                } else {
                    return self.set_notice(hwnd, format!("{}의 속성 창을 열 수 없습니다. 개체를 눌러 고른 뒤 다시 하세요.", target.kind.label()));
                }
            }
            Kind::Header | Kind::Footer => MenuCommand::HeaderFooterDialog,
            Kind::PageHide => MenuCommand::HideBodyPage,
            Kind::PageNumberPosition => MenuCommand::PageNumberPlacement,
            Kind::Hyperlink | Kind::ClickHere | Kind::CharOverlap | Kind::IndexMark | Kind::HiddenComment | Kind::FieldInput
            | Kind::MailMerge | Kind::CrossReference | Kind::Bookmark => {
                return self.modify_control_data(hwnd, target);
            }
            kind => return self.set_notice(hwnd, format!("{} 고치기 창은 아직 Jueony에 없습니다.", kind.label())),
        };
        self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
    }

    /// 고치기's own dialog for a 하이퍼링크 (하이퍼링크 고치기), 누름틀 (필드 입력 고치기), 글자 겹치기,
    /// 색인 표시, 숨은 설명, 날짜/시간 코드 (날짜/시간), other 필드 입력 field (필드 입력 고치기, 파일
    /// 이름 넣기), 상호 참조 (상호 참조 고치기), 메일 머지 표시 (메일 머지 필드 넣기) or 책갈피 (책갈피
    /// 이름 바꾸기, 12-15), holding the
    /// control's values, as Hangul 2024 opens them (12-14). Its 고치기 (넣기, 설정) changes that
    /// control as one undo step; 링크 지우기 takes the link away.
    fn modify_control_data(&self, hwnd: HWND, target: jueony_editor_native::ModifyTarget) {
        use crate::hyperlink_dialog::HyperlinkEdit;
        use jueony_editor_native::{FieldInputSpec, ModifyData as Data};
        let data = self.preview.try_borrow().ok().and_then(|preview| preview.modify_data(target));
        let (places, folder) = match &data {
            Some(Data::Hyperlink { .. }) => self.hyperlink_places(),
            _ => Default::default(),
        };
        // 새 문서 만들기 in 하이퍼링크 고치기: the file to make before the link changes.
        let mut new_document = None;
        let Some(data) = data else {
            return self.set_notice(hwnd, format!("이 {}은(는) Jueony에서 고칠 수 없습니다.", target.kind.label()));
        };
        // 숨은 설명 opens its own editing screen, as in Hangul 2024 (12-17); the text window below
        // is left for a comment whose screen cannot be made.
        if matches!(data, Data::HiddenComment { .. }) && self.open_hidden_comment_screen(hwnd, target) {
            return;
        }
        self.file_prompt.set(true);
        let changed = match &data {
            Data::Hyperlink { text, uri } => {
                let read = |path: &std::path::Path| self.read_link_places(path);
                crate::hyperlink_dialog::edit_hyperlink(hwnd, text, uri, &places, folder.as_deref(), &read).map(|edit| match edit {
                    HyperlinkEdit::Change(choice) => {
                        new_document = choice.new_document;
                        Data::Hyperlink { text: choice.display, uri: choice.address }
                    }
                    HyperlinkEdit::Remove => Data::Hyperlink { text: text.clone(), uri: String::new() },
                })
            }
            Data::ClickHere { guide, memo, name, editable } => {
                crate::field_input_dialog::edit_click_here(hwnd, guide, memo, name, *editable).and_then(|(spec, editable)| match spec {
                    FieldInputSpec::ClickHere { guide, memo, name } => Some(Data::ClickHere { guide, memo, name, editable }),
                    _ => None,
                })
            }
            Data::CharOverlap { chars, shape, size, inside } => {
                crate::overlap_dialog::edit_overlap(hwnd, chars, *shape, *size, *inside)
                    .map(|choice| Data::CharOverlap { chars: choice.chars, shape: choice.shape, size: choice.size, inside: choice.inside })
            }
            Data::IndexMark { first, second } => {
                crate::index_dialog::edit_mark(hwnd, first, second).map(|(first, second)| Data::IndexMark { first, second })
            }
            // The comment's own paragraphs take the change: their 글자 모양, 문단 모양 and the
            // tables and objects in them stay (12-15).
            Data::HiddenComment { text, objects } => match crate::story_dialog::edit_hidden_comment(hwnd, text, *objects) {
                Ok(Some(crate::story_dialog::HiddenCommentEdit::Change(text))) => Some(Data::HiddenComment { text, objects: *objects }),
                Ok(None) => None,
                // 숨은 설명 지우기 (12-17): the comment goes with all it holds, as one undo step.
                Ok(Some(crate::story_dialog::HiddenCommentEdit::Remove)) => {
                    self.file_prompt.set(false);
                    let _ = unsafe { SetFocus(Some(hwnd)) };
                    return self.delete_marked_control(hwnd, target);
                }
                Err(error) => {
                    self.file_prompt.set(false);
                    return self.set_notice(hwnd, match error {
                        crate::story_dialog::StoryDialogError::InvalidText => "이 숨은 설명은 글이 너무 길거나 글 창에 보일 수 없는 부호가 있어 열 수 없습니다.",
                        _ => "숨은 설명 고치기 창을 열 수 없습니다.",
                    });
                }
            },
            // A 날짜/시간 코드 opens the 날짜/시간 window, as Hangul 2024 does.
            Data::Field { field: field @ FieldInputSpec::Date { .. }, editable } => {
                match super::window_calendar_stamp::modify_date_code(hwnd, field, *editable) {
                    Ok(changed) => changed,
                    Err(_) => {
                        self.file_prompt.set(false);
                        return self.set_notice(hwnd, "날짜/시간 창을 열 수 없습니다.");
                    }
                }
            }
            Data::Field { field, editable } => {
                let files = self.preview.borrow().file_path().map(|path| crate::field_input_dialog::FileNames {
                    name: path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
                    path: path.to_string_lossy().into_owned(),
                }).unwrap_or_default();
                crate::field_input_dialog::edit_field(hwnd, field, *editable, super::window_calendar_stamp::local_time(), files)
                    .map(|(chosen, editable)| Data::Field { field: crate::field_input_dialog::keep_shown(field, self.field_with_item_value(chosen)), editable })
            }
            Data::MailMerge { name } => {
                let existing = self.preview.borrow().mail_merge_fields();
                crate::mail_merge_dialog::edit_field_name(hwnd, existing, name).map(|name| Data::MailMerge { name: name.trim().to_owned() })
            }
            Data::CrossReference { kind, content, target, link, open, .. } => {
                let targets = self.preview.borrow().reference_targets();
                // A path from the document's folder is read from there, here and when it is set.
                self.preview.borrow().sync_reference_folder();
                let folder = self.preview.borrow().file_path().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
                crate::cross_reference_dialog::edit_reference(
                    hwnd, targets, *kind, *content, target, *link, *open, folder.as_deref(), &|path| self.reference_targets_in_file(path),
                ).map(|edit| Data::CrossReference { kind: edit.kind, content: edit.content, target: edit.target, shown: edit.shown, link: edit.link, open: edit.open })
            }
            // 책갈피 이름 바꾸기 (Hangul 2024, 12-15), for a 책갈피 and a 블록 책갈피 alike.
            Data::Bookmark { name, others } => crate::bookmark_dialog::rename(hwnd, name, others.clone())
                .map(|name| Data::Bookmark { name, others: others.clone() }),
            Data::DateText { .. } => None,
        };
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(changed) = changed else { return };
        if let Some((path, _)) = &new_document {
            if let Err(message) = self.make_linked_document(path) {
                return self.set_notice(hwnd, message);
            }
        }
        let result = self.preview.borrow_mut().set_modify_data(target, &changed);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                if let Some((path, true)) = &new_document {
                    self.edit_linked_document(hwnd, path);
                }
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, format!("이 {}에는 그 내용을 적용할 수 없습니다.", target.kind.label())),
        }
    }

    /// Takes the 색인 표시 or 숨은 설명 `target` away as one undo step, the text staying.
    pub(super) fn delete_marked_control(&self, hwnd: HWND, target: jueony_editor_native::ModifyTarget) {
        let result = self.preview.borrow_mut().delete_marked_control(target);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, format!("이 {}은(는) 지울 수 없습니다.", target.kind.label())),
        }
    }

    /// Whether 고치기 has something to open (편집 > 고치기 is greyed otherwise).
    pub(super) fn can_modify_control(&self, hwnd: HWND) -> bool {
        self.object_properties_command(hwnd).is_some() || self.preview.try_borrow().is_ok_and(|preview| {
            preview.boxed_table().is_some() || preview.cell_has_focus() || preview.cell_view_active() || preview.modify_target().is_some()
                || preview.hidden_comment_at_caret().is_some()
        })
    }

    /// Backspace or Delete with the caret of a chosen text box (F2) right at a 숨은 설명: Hangul 2024
    /// asks before taking one (12-17 in cells; 12-18 a comment in a text box keeps the caret in
    /// the box right after it), and Jueony's caret has one place for both sides, so both keys ask
    /// as in a cell. Yes takes it away with what it holds as one undo step and the caret stays.
    /// True when a comment was there.
    pub(super) fn confirm_text_box_comment_delete(&self, hwnd: HWND, owner: jueony_editor_native::BodyObjectAddress, acp: u32) -> bool {
        let comment = self.preview.try_borrow().ok().and_then(|preview| preview.text_box_comment_at(owner, acp));
        let Some(comment) = comment else { return false };
        self.file_prompt.set(true);
        let yes = ask_delete(hwnd, &marked_control_question(jueony_editor_native::ModifyKind::HiddenComment));
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if yes {
            self.clear_rectangle_caret();
            self.delete_hidden_comment(hwnd, &comment);
            if let Some(target) = self.rectangle_caret_target(hwnd).filter(|target| target.owner == owner) {
                self.enter_rectangle_caret(hwnd, target, acp);
            }
        }
        true
    }

    /// Hangul asks before Backspace right after or Delete right before a 덧말, and before Delete
    /// right before a 차례 표식 inside a paragraph (12-14: "[덧말] 을 지울까요?" and
    /// "[제목 차례] 를 지울까요?", 지움/취소). True when the key was taken here.
    pub(super) fn confirm_control_delete(&self, hwnd: HWND, back: bool) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return false;
        }
        // Backspace right after a 글자 겹치기 or Delete right in front of it asks first, as in
        // Hangul 2024 (12-16: "[글자 겹치기] 를 지울까요?", 지움/취소), and 지움 takes the control away.
        if self.preview.try_borrow().is_ok_and(|preview| preview.char_overlap_to_delete(back).is_some() || preview.cell_char_overlap_to_delete(back).is_some()) {
            self.file_prompt.set(true);
            let yes = ask_delete(hwnd, "글자 겹치기를 지울까요?");
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            if !yes {
                return true;
            }
            let result = self.preview.borrow_mut().delete_char_overlap_at_caret();
            match result {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Err(_) => self.set_notice(hwnd, "이 글자 겹치기는 지울 수 없습니다."),
            }
            return true;
        }
        // The same question for Backspace right after one (or Delete right in front of one) in a
        // cell of a table inside a table cell, and for Backspace with a merged cell chosen whose
        // text ends with one (12-17).
        if self.preview.try_borrow().is_ok_and(|preview| {
            preview.nested_char_overlap_to_delete(back) || (back && preview.merged_cell_char_overlap().is_some())
        }) {
            self.file_prompt.set(true);
            let yes = ask_delete(hwnd, "글자 겹치기를 지울까요?");
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            if !yes {
                return true;
            }
            let result = self.preview.borrow_mut().change_table_char_overlap(None);
            match result {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Err(_) => self.set_notice(hwnd, "이 글자 겹치기는 지울 수 없습니다."),
            }
            return true;
        }
        // Delete right before a field in a table cell, or Backspace right after it: Hangul 2024 asks
        // "[(A1): 상호 참조] 를 지울까요?" (also 하이퍼링크, 누름틀; 지움/취소) and 지움 takes the field
        // and its text away (12-17).
        let field = self.preview.try_borrow().ok().and_then(|preview| preview.cell_field_to_delete(back));
        if let Some(label) = field {
            self.file_prompt.set(true);
            let yes = ask_delete(hwnd, &cell_field_question(label));
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            if !yes {
                return true;
            }
            let result = self.preview.borrow_mut().delete_cell_field_at_caret(back);
            match result {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Err(_) => self.set_notice(hwnd, format!("이 {label}은(는) 지울 수 없습니다.")),
            }
            return true;
        }
        // Delete with the cell caret (or the caret in a cell of a table inside a cell) right at a 숨은
        // 설명: Hangul 2024 puts comments in cells too and asks before taking one (12-17).
        // Backspace with a merged cell chosen whose text ends with one asks the same (12-18), as
        // it does for a 글자 겹치기 there.
        let comment = if back {
            self.preview.try_borrow().ok().and_then(|preview| preview.merged_cell_hidden_comment())
        } else {
            self.preview.try_borrow().ok().filter(|preview| preview.cell_has_focus() || preview.cell_view_active())
                .and_then(|preview| preview.hidden_comment_at_caret())
        };
        if let Some(comment) = comment {
            self.file_prompt.set(true);
            let yes = ask_delete(hwnd, &marked_control_question(jueony_editor_native::ModifyKind::HiddenComment));
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            if yes {
                self.delete_hidden_comment(hwnd, &comment);
            }
            return true;
        }
        // Delete with the cell caret right in front of a 각주/미주 mark (a merged cell's too), or
        // BackSpace right after it: Hangul 2024 asks before taking the note away from a cell (12-17,
        // "지우기").
        // A cell of a table inside a table cell asks the same (12-18).
        let note = self.preview.try_borrow().ok().and_then(|preview| {
            preview.nested_note_to_delete(back).map(|kind| (kind, true)).or_else(|| preview.cell_note_to_delete(back).map(|kind| (kind, false)))
        });
        if let Some((kind, nested)) = note {
            self.file_prompt.set(true);
            let yes = ask_delete(hwnd, match kind { BodyNoteKind::Footnote => "각주를 지울까요?", BodyNoteKind::Endnote => "미주를 지울까요?" });
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            if yes {
                let result = if nested {
                    self.preview.borrow_mut().delete_nested_note_at_caret()
                } else {
                    self.preview.borrow_mut().delete_cell_note_at_caret()
                };
                match result {
                    Ok(()) => {
                        self.sync_active_tsf(&mut self.preview.borrow_mut());
                        self.refresh_file_view(hwnd);
                    }
                    Err(_) => self.set_notice(hwnd, "이 주석은 지울 수 없습니다."),
                }
            }
            return true;
        }
        // Delete right before a 색인 표시 or 숨은 설명: Hangul 2024 asks "[색인 표시] 를 지울까요?"
        // or "[숨은 설명] 을 지울까요?" (지움/취소) and 지움 takes the control, with what a 숨은
        // 설명 holds, away (12-17).
        let marked = (!back).then(|| self.preview.try_borrow().ok().and_then(|preview| preview.marked_control_to_delete())).flatten();
        if let Some(target) = marked {
            self.file_prompt.set(true);
            let yes = ask_delete(hwnd, &marked_control_question(target.kind));
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            if yes {
                self.delete_marked_control(hwnd, target);
            }
            return true;
        }
        let found = self.preview.try_borrow().ok().and_then(|preview| {
            if preview.ruby_to_delete(back).is_some() || preview.cell_ruby_to_delete(back).is_some() {
                return Some((Some(()), None));
            }
            (!back).then(|| preview.contents_mark_to_delete()).flatten().map(|title| (None, Some(title)))
        });
        let Some((ruby, mark)) = found else { return false };
        let question = match mark {
            Some(true) => "제목 차례 표시를 지울까요?",
            Some(false) => "차례 숨기기 표시를 지울까요?",
            None => "덧말을 본말과 함께 지울까요?",
        };
        self.file_prompt.set(true);
        let yes = ask_delete(hwnd, question);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if !yes {
            return true;
        }
        let result = if ruby.is_some() {
            self.preview.borrow_mut().delete_ruby_at_caret()
        } else {
            self.preview.borrow_mut().remove_contents_mark_at_caret()
        };
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, if ruby.is_some() { "이 덧말은 지울 수 없습니다." } else { "이 차례 표시는 지울 수 없습니다." }),
        }
        true
    }

    /// Hangul's 공공누리 넣기: the chosen type goes in at the caret as text.
    pub(super) fn insert_body_kogl(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::kogl_dialog::choose(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(text) = chosen {
            self.put_body_text(hwnd, &text);
            self.set_notice(hwnd, "공공누리 유형을 글자로 넣었습니다. 그림 표시는 넣지 않습니다.");
        }
    }

    /// Hangul's CCL 넣기: the chosen licence goes in at the caret as its short name.
    pub(super) fn insert_body_ccl(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::ccl_dialog::choose(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(text) = chosen {
            self.put_body_text(hwnd, &text);
            self.set_notice(hwnd, &format!("{text} 표시를 글자로 넣었습니다. 그림 표시는 넣지 않습니다."));
        }
    }

    /// Hangul's 정렬: sorts the paragraphs the selection runs through.
    pub(super) fn sort_body_paragraphs(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.preview.borrow().has_body_span() {
            return self.set_notice(hwnd, "정렬할 문단을 두 개 이상 걸쳐 선택하세요.");
        }
        self.file_prompt.set(true);
        let order = crate::sort_dialog::choose_order(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(order) = order else { return };
        let result = self.preview.borrow_mut().sort_selected_paragraphs(order);
        match result {
            Ok(count) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("문단 {count}개를 정렬했습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "선택한 문단은 정렬할 수 없습니다. 표나 개체가 없는 본문 문단만 선택하세요."),
        }
    }

    /// Hangul's 문서 찾기: looks through a folder's documents for words and opens the chosen one.
    pub(super) fn find_body_document(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let start = self.preview.borrow().file_path().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf)
            .or_else(|| std::env::var_os("USERPROFILE").map(|home| std::path::PathBuf::from(home).join("Documents")))
            .unwrap_or_default();
        self.file_prompt.set(true);
        let chosen = crate::document_find_dialog::find_document(hwnd, start);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(path) = chosen else { return };
        if self.confirm_document_change(hwnd) {
            self.open_document_path(hwnd, path);
        }
    }

    /// Hangul's 문서 끼워 넣기: the chosen document's body text goes in at the caret, a
    /// paragraph for a paragraph. Tables, pictures and shapes of that document stay behind.
    pub(super) fn insert_body_document(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().body_insertion().is_err() {
            return self.set_notice(hwnd, "문서를 끼워 넣을 본문 위치에 선택 없이 커서를 놓으세요.");
        }
        self.file_prompt.set(true);
        let path = crate::file_dialog::open_document(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Ok(Some(path)) = path else { return };
        let lines = std::fs::read(&path).ok().and_then(|bytes| {
            let mut other = jueony_editor_native::open();
            let version = other.open_read_only_document(&bytes).ok()?;
            let mut lines = Vec::new();
            for section in 0.. {
                if other.paragraph(version, jueony_editor_native::Paragraph { section, index: 0 }).is_err() {
                    break;
                }
                for index in 0.. {
                    let Ok(text) = other.paragraph(version, jueony_editor_native::Paragraph { section, index }) else { break };
                    lines.push(text.chars().filter(|ch| !ch.is_control() || *ch == '\t').collect::<String>());
                }
            }
            Some(lines)
        });
        let Some(lines) = lines.filter(|lines| lines.iter().any(|line| !line.is_empty())) else {
            return self.set_notice(hwnd, "이 문서에서는 끼워 넣을 본문 글자를 읽지 못했습니다.");
        };
        let result = self.preview.borrow_mut().insert_lines(&lines);
        match result {
            Ok(count) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("문단 {count}개를 끼워 넣었습니다. 표·그림·모양은 가져오지 않습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 문서를 끼워 넣을 수 없습니다."),
        }
    }

    /// Hangul's 입력 도우미 > 글자 겹치기 (12-15): the letters go in as a 글자 겹치기 control with
    /// the chosen 겹치기 종류, 글자 크기 조절 and 모양 안에 글자 겹치기, in place of the selection.
    /// In a table cell or the selected text box it goes in as a control too (12-16), and in a cell
    /// of a table inside a table cell and at the end of a chosen merged cell (12-17). Where a
    /// control still cannot go, a circle or square around one number or letter goes in as its
    /// enclosed character.
    pub(super) fn overlap_body_characters(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let selection = self.preview.borrow().selected_body_text().unwrap_or_default();
        self.file_prompt.set(true);
        let chosen = crate::overlap_dialog::choose_overlap(hwnd, selection.trim());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = chosen else { return };
        let result = self.preview.borrow_mut().insert_char_overlap(&choice.chars, choice.shape, choice.size, choice.inside);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => match crate::overlap_dialog::enclosed_character(&choice) {
                Some(text) => self.put_body_text(hwnd, &text),
                None => self.set_notice(hwnd, "이 위치에는 글자 겹치기를 넣을 수 없습니다. 본문 문단에 커서를 놓고 다시 하세요."),
            },
        }
    }

    /// 글자 겹치기 asked for from a 머리말/꼬리말 or 각주/미주 box's context menu (Hangul 2024 puts
    /// one in a header or a note being edited, 12-16): after the box applied `text`, the dialog
    /// opens for the box's block (`units`, UTF-16 offsets in `text`) and the control goes into the
    /// story paragraph in place of it, as one undo step.
    pub(super) fn overlap_story_characters(
        &self, hwnd: HWND, story: jueony_editor_native::StoryParagraph, text: &str, units: (usize, usize),
    ) {
        let byte = |offset: usize| text.char_indices().map(|(index, _)| index).chain([text.len()])
            .find(|&index| text[..index].encode_utf16().count() == offset);
        let (Some(start), Some(end)) = (byte(units.0), byte(units.1)) else {
            return self.set_notice(hwnd, "이 위치에는 글자 겹치기를 넣을 수 없습니다.");
        };
        self.file_prompt.set(true);
        let chosen = crate::overlap_dialog::choose_overlap(hwnd, text[start..end].trim());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = chosen else { return };
        let result = self.preview.borrow_mut().insert_char_overlap_in_story(story, start..end, &choice.chars, choice.shape, choice.size, choice.inside);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 글자 겹치기를 넣을 수 없습니다."),
        }
    }

    /// 글자 겹치기 asked for from the box of a 머리말/꼬리말 that already holds some (`marked` is the
    /// box's text, [`jueony_editor_native::OVERLAP_MARK`] for each, `units` its block in UTF-16):
    /// over a mark, or right after one with nothing selected, the 글자 겹치기 고치기 window opens
    /// for that one (12-17); elsewhere a new one goes in as from a plain header's box.
    pub(super) fn overlap_marked_story(
        &self, hwnd: HWND, story: jueony_editor_native::StoryParagraph, marked: &str, units: (usize, usize),
    ) {
        match crate::edit_box_conversion::marked_overlap_target(marked, units) {
            Some(crate::edit_box_conversion::MarkedTarget::Mark(index)) => {
                let found = self.preview.borrow().story_overlaps(story).into_iter().nth(index);
                let Some((at, jueony_editor_native::ModifyData::CharOverlap { chars, shape, size, inside })) = found else {
                    return self.set_notice(hwnd, "이 글자 겹치기는 고칠 수 없습니다.");
                };
                self.file_prompt.set(true);
                let chosen = crate::overlap_dialog::edit_overlap(hwnd, &chars, shape, size, inside);
                self.file_prompt.set(false);
                let _ = unsafe { SetFocus(Some(hwnd)) };
                let Some(choice) = chosen else { return };
                let result = self.preview.borrow_mut().change_char_overlap_in_story(story, at, Some((choice.chars.as_str(), choice.shape, choice.size, choice.inside)));
                match result {
                    Ok(()) => {
                        self.sync_active_tsf(&mut self.preview.borrow_mut());
                        self.refresh_file_view(hwnd);
                    }
                    Err(_) => self.set_notice(hwnd, "이 글자 겹치기는 고칠 수 없습니다."),
                }
            }
            Some(crate::edit_box_conversion::MarkedTarget::Text(plain, start, end)) => {
                // UTF-16 offsets in the letters without the marks.
                let units = (plain[..start].encode_utf16().count(), plain[..end].encode_utf16().count());
                self.overlap_story_characters(hwnd, story, &plain, units);
            }
            None => self.set_notice(hwnd, "글자 겹치기 표시(￼)가 든 블록에는 글자 겹치기를 넣을 수 없습니다."),
        }
    }

    /// Hangul's 입력 도우미 > 로마자 등록: saves the spelling 로마자로 바꾸기 uses for a word.
    pub(super) fn register_body_romanization(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let selection = self.preview.borrow().selected_body_text().unwrap_or_default();
        let selection = selection.trim();
        let start = if crate::romanize::has_hangul(selection) { format!("{selection}=") } else { String::new() };
        self.file_prompt.set(true);
        let typed = crate::story_dialog::edit_single_line(hwnd, "로마자 등록", "한글=로마자 (예: 서울=Seoul)", &start);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Ok(Some(typed)) = typed else { return };
        let Some((word, roman)) = typed.split_once('=').map(|(word, roman)| (word.trim(), roman.trim()))
            .filter(|(word, roman)| crate::romanize::has_hangul(word) && !roman.is_empty())
        else {
            return self.set_notice(hwnd, "한글=로마자 꼴로 넣으세요. 예: 서울=Seoul");
        };
        let mut romans = crate::phrases::load_romans();
        crate::phrases::upsert(&mut romans, word, roman);
        if crate::phrases::save_romans(&romans) {
            self.set_notice(hwnd, &format!("{word} → {roman} 등록했습니다. 로마자로 바꾸기에 쓰입니다."));
        } else {
            self.set_notice(hwnd, "로마자 등록을 저장하지 못했습니다.");
        }
    }

    /// Hangul's 입력 도우미 > 외래어 표기: the selected foreign word becomes the Hangul spelling
    /// the user gives it, which is kept for the next time.
    pub(super) fn convert_body_loanword(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some((range, text)) = self.preview.borrow().selected_body_range().filter(|(_, text)| !text.trim().is_empty()) else {
            return self.set_notice(hwnd, "한글 표기로 바꿀 외래어를 먼저 선택하세요.");
        };
        let key = text.trim().to_lowercase();
        let mut loanwords = crate::phrases::load_loanwords();
        let known = loanwords.iter().find(|entry| entry.short == key).map(|entry| entry.text.clone()).unwrap_or_default();
        self.file_prompt.set(true);
        let typed = crate::story_dialog::edit_single_line(hwnd, "외래어 표기", &format!("'{}'의 한글 표기", text.trim()), &known);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Ok(Some(typed)) = typed else { return };
        let spelling = typed.trim();
        if spelling.is_empty() {
            return;
        }
        crate::phrases::upsert(&mut loanwords, &key, spelling);
        let _ = crate::phrases::save_loanwords(&loanwords);
        let result = self.preview.borrow_mut().replace_body_range(range, spelling);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{} → {spelling}", text.trim()));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "선택한 글자는 바꿀 수 없습니다."),
        }
    }

    /// Hangul's 한자 입력 (F9): picks a Hanja for the syllable before the caret or the selected one.
    pub(super) fn convert_body_hanja(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // As in Hangul, a word before the caret goes first: the user's own words, then the Hanja
        // dictionary's (한자 단어 등록's 바꾸기 only steers that dialog's 한자로 button).
        let words = crate::hanja_words::load();
        // The block a 머리말/꼬리말, 각주/미주 or 글상자 box left, while it stands (Hangul converts a
        // block in the story being edited): its word or syllable, one undo step.
        let story = self.preview.borrow().story_conversion_block();
        if let Some((_, text, (anchor, focus))) = story {
            let target = crate::edit_box_conversion::hanja_target(&text, anchor.min(focus)..anchor.max(focus), &words);
            self.file_prompt.set(true);
            let replacement = if target.is_none() {
                crate::hanja_dialog::report_nothing_to_convert(hwnd);
                None
            } else {
                crate::edit_box_conversion::choose_hanja_replacement(hwnd, target)
            };
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let Some(replacement) = replacement else { return };
            let result = self.preview.borrow_mut().convert_story_block(|_, _, _| Some(replacement.encode_utf16().collect()));
            match result {
                Ok(_) => self.refresh_file_view(hwnd),
                Err(_) => self.set_notice(hwnd, "이 위치의 글자는 한자로 바꿀 수 없습니다."),
            }
            return;
        }
        {
            let found = {
                let preview = self.preview.borrow();
                crate::hanja_dialog::merged_word_target(preview.hanja_word_target(&words), preview.hanja_dictionary_target())
            };
            if let Some((range, hangul, written)) = found {
                self.file_prompt.set(true);
                let choice = crate::hanja_dialog::choose_hanja_word(hwnd, &hangul, written);
                self.file_prompt.set(false);
                let _ = unsafe { SetFocus(Some(hwnd)) };
                let Some((hanja, form)) = choice else { return };
                let replacement = crate::hanja_words::formatted_word(&hanja, &hangul, form);
                let result = self.preview.borrow_mut().replace_body_range(range, &replacement);
                match result {
                    Ok(()) => {
                        self.sync_active_tsf(&mut self.preview.borrow_mut());
                        self.refresh_file_view(hwnd);
                    }
                    Err(_) => self.set_notice(hwnd, "이 위치의 글자는 한자로 바꿀 수 없습니다."),
                }
                return;
            }
        }
        // Hangul answers F9 with an error box when there is no Hangul with Hanja at the caret.
        let found = self.preview.borrow().hanja_target().filter(|(_, syllable)| !crate::hanja::candidates(*syllable).is_empty());
        let Some((range, syllable)) = found else {
            self.file_prompt.set(true);
            crate::hanja_dialog::report_nothing_to_convert(hwnd);
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            return;
        };
        self.file_prompt.set(true);
        let choice = crate::hanja_dialog::choose_hanja(hwnd, syllable);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((hanja, form)) = choice else { return };
        let replacement = crate::hanja::formatted(hanja, syllable, form);
        let result = self.preview.borrow_mut().replace_body_range(range, &replacement);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치의 글자는 한자로 바꿀 수 없습니다."),
        }
    }

    /// Hangul's 한자 부수/총획수로 입력 (Ctrl+F9) or 한자 새김 입력 (Ctrl+Shift+F9, `meaning`): the
    /// chosen Hanja goes in at the caret.
    pub(super) fn input_hanja(&self, hwnd: HWND, meaning: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = if meaning {
            crate::hanja_input_dialogs::choose_by_meaning(hwnd)
        } else {
            crate::hanja_input_dialogs::choose_by_radical(hwnd)
        };
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(hanja) = chosen else { return };
        let mut preview = self.preview.borrow_mut();
        if preview.insert_character(hanja) {
            self.sync_active_tsf(&mut preview);
            drop(preview);
            self.refresh_file_view(hwnd);
        } else {
            drop(preview);
            self.set_notice(hwnd, "이 위치에는 한자를 넣을 수 없습니다.");
        }
    }

    /// Hangul's 한자 단어 등록 (Ctrl+Alt+F9): registers a Hangul word and its Hanja (which
    /// 한자로 바꾸기 then offers first), and sets how the dialog's 한자로 button converts.
    pub(super) fn register_hanja_word(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let word = self.preview.borrow().hangul_word_before_caret().unwrap_or_default();
        let mut words = crate::hanja_words::load();
        self.file_prompt.set(true);
        let chosen = crate::hanja_word_dialog::register(hwnd, &word, words.mode);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((hangul, hanja, mode)) = chosen else { return };
        words.mode = mode;
        let added = words.add(&hangul, &hanja);
        match crate::hanja_words::save(&words) {
            Ok(()) if added => self.set_notice(hwnd, &format!("한자 단어를 등록했습니다: {hangul} → {hanja}")),
            Ok(()) => self.set_notice(hwnd, &format!("이미 등록된 한자 단어입니다: {hangul} → {hanja}")),
            Err(_) => self.set_notice(hwnd, "한자 단어를 저장하지 못했습니다."),
        }
    }

    /// Hangul's OLE 개체 삽입 (Ctrl+N,O): Windows' 개체 삽입 dialog, then the object at the caret.
    pub(super) fn insert_ole_object(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.preview.borrow().can_insert_document() {
            return self.set_notice(hwnd, "OLE 개체는 본문의 캐럿 자리에 넣습니다. 블록을 풀고 본문에 캐럿을 두세요.");
        }
        self.file_prompt.set(true);
        let chosen = crate::ole_insert::choose(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let embedding = match chosen {
            Ok(Some(embedding)) => embedding,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "개체를 만들지 못했습니다. 그 개체를 만드는 프로그램이 설치되어 있는지 확인하세요."),
        };
        self.place_ole_object(hwnd, embedding);
    }

    /// 붙이기 of an OLE object another program copied, when nothing Jueony pastes before it (its own
    /// formats, HTML or text) is on the clipboard: embedded as copied, as Hangul does, or with
    /// 환경 설정's 그림(메타 파일) 형식으로 개체 붙이기 as a picture of it. Returns whether it took
    /// the paste.
    pub(super) fn paste_copied_object(&self, hwnd: HWND) -> bool {
        use crate::clipboard::{PasteFormat, WindowsClipboard};
        if !matches!(WindowsClipboard::paste_format(), None | Some(PasteFormat::Png)) || !crate::ole_insert::clipboard_has_object() {
            return false;
        }
        if crate::phrases::preference(crate::phrases::OBJECT_PASTE_AS_PICTURE) {
            // Without a picture of it the clipboard's own picture, if any, goes in as usual.
            let Some(png) = crate::ole_insert::clipboard_picture() else { return false };
            self.run_edit_key(hwnd, |preview| {
                let tab = self.active_document_tab();
                preview.clipboard_with_tab_guard(ClipboardCommand::Paste, &mut crate::clipboard::PictureClipboard(Some(png)), || self.active_document_tab() == tab);
            });
            return true;
        }
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return true;
        }
        if !self.preview.borrow().can_insert_document() {
            self.set_notice(hwnd, "OLE 개체는 본문의 캐럿 자리에 붙입니다. 블록을 풀고 본문에 캐럿을 두세요.");
            return true;
        }
        match crate::ole_insert::paste_object() {
            Ok(embedding) => self.place_ole_object(hwnd, embedding),
            Err(_) => self.set_notice(hwnd, "복사한 개체를 붙이지 못했습니다. 그 개체를 만든 프로그램이 설치되어 있는지 확인하세요."),
        }
        true
    }

    /// The object at the caret, placed 어울림 as in Hangul; a new one opens in its program.
    fn place_ole_object(&self, hwnd: HWND, embedding: crate::ole_insert::OleEmbedding) {
        let before = self.preview.borrow().body_ole_objects();
        let result = self.preview.borrow_mut().insert_ole_object(&embedding.storage, embedding.width, embedding.height, embedding.icon, embedding.link);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                // 새로 만들기: the object's program opens it for its first content, as in Hangul.
                let inserted = embedding.new.then(|| self.preview.borrow().body_ole_objects()).into_iter().flatten()
                    .find(|object| object.storage == embedding.storage && !before.contains(object));
                if let Some(object) = inserted {
                    self.edit_ole_object(hwnd, object, true);
                }
            }
            Err(_) => self.set_notice(hwnd, "이 자리에는 OLE 개체를 넣을 수 없습니다."),
        }
    }

    /// Hangul's 메일 머지 필드 넣기 (Ctrl+K,M): a field named in the dialog, showing `{{이름}}`.
    pub(super) fn insert_mail_merge_field(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.preview.borrow().can_insert_mail_merge_field() {
            return self.set_notice(hwnd, "메일 머지 필드는 본문이나 표 칸의 캐럿 자리에 넣습니다. 블록을 풀고 캐럿을 두세요.");
        }
        let existing = self.preview.borrow().mail_merge_fields();
        self.file_prompt.set(true);
        let chosen = crate::mail_merge_dialog::field_name(hwnd, existing);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(name) = chosen else { return };
        let result = self.preview.borrow_mut().insert_mail_merge_field(&name);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 자리에는 메일 머지 필드를 넣을 수 없습니다."),
        }
    }

    /// Hangul's 개체 보호하기 on the selected picture, equation or drawing object.
    pub(super) fn protect_body_object(&self, hwnd: HWND) {
        let result = self.preview.borrow_mut().protect_focused_object();
        match result {
            Ok(true) => {
                self.set_notice(hwnd, "선택한 개체를 보호했습니다.");
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "선택한 개체는 이미 보호되어 있습니다."),
            Err(_) => self.set_notice(hwnd, "보호할 개체를 먼저 선택하세요."),
        }
    }

    /// Hangul's 모든 보호 개체 해제하기.
    pub(super) fn release_body_objects(&self, hwnd: HWND) {
        let result = self.preview.borrow_mut().release_protected_objects();
        match result {
            Ok(0) => self.set_notice(hwnd, "보호된 개체가 없습니다."),
            Ok(count) => {
                self.set_notice(hwnd, &format!("보호된 개체 {count}개를 모두 해제했습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "보호된 개체를 해제할 수 없습니다."),
        }
    }

    /// Hangul's 조판 부호 지우기: removes the chosen control codes from the selection, or from the
    /// whole document when nothing is selected.
    pub(super) fn remove_body_control_codes(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let kinds = crate::control_codes_dialog::choose_control_codes(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(kinds) = kinds else { return };
        let result = self.preview.borrow_mut().remove_control_codes(kinds);
        match result {
            Ok((0, 0)) => self.set_notice(hwnd, "지울 조판 부호가 없습니다."),
            Ok((removed, 0)) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("조판 부호 {removed}개를 지웠습니다."));
                self.refresh_file_view(hwnd);
            }
            Ok((removed, kept)) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!(
                    "조판 부호 {removed}개를 지웠습니다. 하이퍼링크와 개체가 함께 있는 문단의 {kept}개는 남겼습니다."
                ));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "조판 부호를 지울 수 없습니다. 본문에서 다시 시도하세요."),
        }
    }

    /// Hangul's 글자 바꾸기 (대문자/소문자, 전각/반각, 일어): runs only on a block, as in Hangul.
    pub(super) fn convert_body_characters(&self, hwnd: HWND, dialog: crate::character_conversion_dialog::Dialog) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.preview.borrow().has_character_conversion_block() {
            return self.set_notice(hwnd, "바꿀 글자를 블록으로 먼저 설정하세요.");
        }
        self.file_prompt.set(true);
        let chosen = crate::character_conversion_dialog::choose(hwnd, dialog);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(conversion) = chosen else { return };
        let result = self.preview.borrow_mut().convert_selected_characters(conversion);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "블록의 글자를 바꿨습니다.");
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "블록에 바꿀 글자가 없습니다."),
            Err(_) => self.set_notice(hwnd, "이 블록의 글자는 바꿀 수 없습니다. 다시 블록을 설정하세요."),
        }
    }

    /// Hangul's 간체/번체 바꾸기 (Alt+Shift+F9): the block's Chinese ideographs as traditional or
    /// simplified. Runs only on a block, as in Hangul.
    pub(super) fn convert_body_chinese(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // With no body block, the block a 머리말/꼬리말, 각주/미주 or 글상자 box left (Hangul runs it
        // on a block in the story being edited).
        let story = !self.preview.borrow().has_character_conversion_block()
            && self.preview.borrow().story_conversion_block().is_some();
        if !story && !self.preview.borrow().has_character_conversion_block() {
            return self.set_notice(hwnd, "바꿀 한자를 본문에서 블록으로 먼저 설정하세요.");
        }
        self.file_prompt.set(true);
        let chosen = crate::character_conversion_dialog::choose_chinese(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(traditional) = chosen else { return };
        let result = if story {
            self.preview.borrow_mut().convert_story_block(|text, start, end| crate::edit_box_conversion::chinese_selection(text, start, end, traditional))
        } else {
            self.preview.borrow_mut().convert_selected_chinese(traditional)
        };
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, if traditional { "블록의 간체를 번체로 바꿨습니다." } else { "블록의 번체를 간체로 바꿨습니다." });
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "블록에 바꿀 한자가 없습니다."),
            Err(_) => self.set_notice(hwnd, "이 블록의 한자는 바꿀 수 없습니다. 본문에서 다시 블록을 설정하세요."),
        }
    }

    /// Hangul's 한글로 바꾸기 (Alt+F9): the block's Hanja (and 구결) as Hangul, asking for each
    /// Hanja with several readings as Hangul does. Runs only on a block, as in Hangul.
    pub(super) fn convert_body_to_hangul(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let source = self.preview.borrow().hangul_conversion_source();
        let Ok(source) = source else {
            let story = self.preview.borrow().story_conversion_block();
            if let Some((_, text, range)) = story {
                return self.convert_story_to_hangul(hwnd, &text, range);
            }
            return self.set_notice(hwnd, "한글로 바꿀 한자를 본문에서 블록으로 먼저 설정하세요.");
        };
        // The dialogs run with no borrow of the preview held.
        self.file_prompt.set(true);
        let planned = crate::hangul_conversion_dialog::choose_options(hwnd).map(|options| {
            let mut choose = |hanja: char, readings: &[char]| crate::hangul_conversion_dialog::choose_reading(hwnd, hanja, readings);
            source.plan(options, &mut choose)
        });
        self.file_prompt.set(false);
        let result = planned.map(|planned| self.preview.borrow_mut().apply_hangul_conversion(&source, planned));
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match result {
            None => {}
            Some(Ok(true)) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "블록의 한자를 한글로 바꿨습니다.");
                self.refresh_file_view(hwnd);
            }
            Some(Ok(false)) => self.set_notice(hwnd, "블록에 한글로 바꿀 글자가 없습니다."),
            Some(Err(_)) => self.set_notice(hwnd, "이 블록의 한자는 바꿀 수 없습니다. 본문에서 다시 블록을 설정하세요."),
        }
    }

    /// 한글로 바꾸기 on the block a 머리말/꼬리말, 각주/미주 or 글상자 box left: `text` is the story's
    /// text and `range` the block's ends in it (UTF-8 bytes). One undo step, as in Hangul.
    fn convert_story_to_hangul(&self, hwnd: HWND, text: &str, range: (usize, usize)) {
        let units: Vec<u16> = text.encode_utf16().collect();
        let offset = |byte: usize| text.get(..byte).map(|prefix| prefix.encode_utf16().count());
        let (Some(anchor), Some(focus)) = (offset(range.0), offset(range.1)) else { return };
        let (start, end) = (anchor.min(focus), anchor.max(focus));
        // The dialogs run with no borrow of the preview held.
        self.file_prompt.set(true);
        let planned = crate::hangul_conversion_dialog::choose_options(hwnd).map(|options| {
            let mut choose = |hanja: char, readings: &[char]| crate::hangul_conversion_dialog::choose_reading(hwnd, hanja, readings);
            crate::edit_box_conversion::hangul_selection(&units, start, end, options, &mut choose)
        });
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(planned) = planned else { return };
        let result = self.preview.borrow_mut().convert_story_block(|current, from, to| {
            (current == units.as_slice() && (from, to) == (start, end)).then_some(planned).flatten()
        });
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "블록의 한자를 한글로 바꿨습니다.");
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "블록에 한글로 바꿀 글자가 없습니다."),
            Err(_) => self.set_notice(hwnd, "이 블록의 한자는 바꿀 수 없습니다. 다시 블록을 설정하세요."),
        }
    }

    /// Hangul's 새 번호로 시작: asks which numbering restarts and from which number.
    pub(super) fn insert_body_new_number(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let choice = crate::new_number_dialog::choose_new_number(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((kind, start)) = choice else { return };
        let name = ["쪽 번호", "각주 번호", "미주 번호", "그림 번호", "표 번호", "수식 번호"][usize::from(kind.min(5))];
        let result = self.preview.borrow_mut().insert_new_number(kind, start);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{name}를 {start}부터 새로 시작합니다."));
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 새 번호를 넣을 수 없습니다. 선택을 풀고 본문 문단에 커서를 놓으세요."),
        }
    }

    /// Hangul's 하이퍼링크: asks what to show and where it leads, then links it at the caret.
    pub(super) fn insert_body_hyperlink(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // A chosen picture or drawing object (or group) takes the link itself, as in Hangul 2024.
        if self.preview.borrow().link_object().is_some() {
            return self.link_chosen_object(hwnd);
        }
        let selected = self.preview.borrow().selected_body_text().unwrap_or_default();
        let (places, folder) = self.hyperlink_places();
        self.file_prompt.set(true);
        let read = |path: &std::path::Path| self.read_link_places(path);
        let choice = crate::hyperlink_dialog::choose_hyperlink(hwnd, &selected, &places, folder.as_deref(), &read);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        // 새 문서 만들기: Hangul 2024 makes the file before it links to it (12-15).
        if let Some((path, _)) = &choice.new_document {
            if let Err(message) = self.make_linked_document(path) {
                return self.set_notice(hwnd, message);
            }
        }
        let result = if choice.ahead {
            self.preview.borrow_mut().insert_hyperlink_ahead(&choice.display, &choice.address)
        } else {
            self.preview.borrow_mut().insert_hyperlink(&choice.display, &choice.address)
        };
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, &format!("{} 주소로 하이퍼링크를 넣었습니다.", choice.label));
                self.refresh_file_view(hwnd);
                if let Some((path, true)) = &choice.new_document {
                    self.edit_linked_document(hwnd, path);
                }
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 하이퍼링크를 넣을 수 없습니다. 본문 한 문단 안에서 누름틀이나 다른 링크와 떨어진 곳을 고르세요."),
        }
    }

    /// 하이퍼링크 with a picture, drawing object or group chosen: the link goes on the object
    /// (on a group, on every object in it), saved as Hangul 2024 saves it (HWPX `href`, HWP
    /// CTRL_DATA; 12-19). An object that has a link opens 하이퍼링크 고치기, whose 링크 지우기
    /// takes it away. Ctrl+클릭 on the object follows it.
    fn link_chosen_object(&self, hwnd: HWND) {
        use crate::hyperlink_dialog::{HyperlinkEdit, object_link_command};
        let current = self.preview.borrow().link_object_command();
        let (places, folder) = self.hyperlink_places();
        self.file_prompt.set(true);
        let read = |path: &std::path::Path| self.read_link_places(path);
        let edit = match &current {
            Some(command) => crate::hyperlink_dialog::edit_hyperlink(hwnd, "", command, &places, folder.as_deref(), &read),
            None => crate::hyperlink_dialog::choose_hyperlink(hwnd, "", &places, folder.as_deref(), &read).map(HyperlinkEdit::Change),
        };
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(edit) = edit else { return };
        let (command, choice) = match edit {
            HyperlinkEdit::Remove => (None, None),
            HyperlinkEdit::Change(choice) => (Some(object_link_command(&choice.address)), Some(choice)),
        };
        if let Some((path, _)) = choice.as_ref().and_then(|choice| choice.new_document.as_ref()) {
            if let Err(message) = self.make_linked_document(path) {
                return self.set_notice(hwnd, message);
            }
        }
        let result = self.preview.borrow_mut().set_object_link(command.as_deref());
        match (result, &choice) {
            (Ok(_), Some(choice)) => {
                self.set_notice(hwnd, &format!("고른 개체에 {} 주소로 하이퍼링크를 넣었습니다. Ctrl을 누른 채 개체를 누르면 따라갑니다.", choice.label));
                self.refresh_file_view(hwnd);
                if let Some((path, true)) = &choice.new_document {
                    self.edit_linked_document(hwnd, path);
                }
            }
            (Ok(_), None) => {
                self.set_notice(hwnd, "고른 개체의 하이퍼링크를 지웠습니다.");
                self.refresh_file_view(hwnd);
            }
            (Err(_), _) => self.set_notice(hwnd, "고른 개체에는 하이퍼링크를 넣을 수 없습니다. 그림이나 그리기 개체를 고르세요."),
        }
    }

    /// Hangul's 새 메모: asks for the memo text and attaches it at the caret.
    pub(super) fn insert_body_memo(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().body_insertion().is_err() {
            return self.set_notice(hwnd, "메모는 선택을 풀고 본문 문단에 커서를 놓은 뒤 넣을 수 있습니다.");
        }
        self.file_prompt.set(true);
        let text = crate::story_dialog::edit_single_line(hwnd, "새 메모", "메모 내용", "");
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let text = match text {
            Ok(Some(text)) if !text.trim().is_empty() => text,
            Ok(_) => return,
            Err(_) => return self.set_notice(hwnd, "새 메모 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().insert_memo(text.trim());
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "메모를 넣었습니다. 메모 바로 옆을 뺀 나머지 글자는 그대로 입력할 수 있습니다.");
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "본문의 이 위치에는 메모를 넣을 수 없습니다."),
        }
    }

    pub(super) fn edit_body_input_field(&self, hwnd: HWND) {
        let cell = self.preview.borrow().cell_input_field_view()
            .map(|(focus, value)| (focus, value.to_owned()));
        if let Some((focus, value)) = cell {
            let tab = self.active_document_tab();
            let opened = self.open_cell_input_field_view(&focus);
            let initial = opened.as_ref().and_then(|view| view.range).unwrap_or(focus.range);
            let selected = crate::story_dialog::inspect_cell_input_field(hwnd, &value, initial);
            if self.active_document_tab() == tab {
                let _ = unsafe { SetFocus(Some(hwnd)) };
                match selected {
                    Ok(Some(range)) => {
                        let captured = self.preview.borrow_mut().capture_cell_input_field_view(&focus, &value, range);
                        if let (true, Some(opened)) = (captured, opened) {
                            if self.persist_cell_input_field_view(opened, &focus, range).is_err() {
                                self.set_notice(hwnd, "누름틀 선택 위치를 저장할 수 없습니다.");
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(_) => self.set_notice(hwnd, "표 셀 누름틀 값 보기 창을 열 수 없습니다."),
                }
            }
            return;
        }
        let target = self.preview.borrow().input_field_at_caret();
        let Ok(Some((version, field))) = target else {
            return self.set_notice(hwnd, "편집할 하나의 본문 누름틀에 캐럿을 놓으세요.");
        };
        let label = field.name.as_deref().unwrap_or("현재 본문 누름틀");
        let opened = self.open_input_field_view(version, &field);
        let value = crate::story_dialog::edit_tracked_single_line(
            hwnd, "누름틀 값 편집", label, &field.value, opened.as_ref().map(|view| view.range),
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let value = match value {
            Ok((value, range)) => {
                if let (Some(opened), Some(range)) = (opened, range) {
                    self.persist_input_field_view(opened, version, &field, range);
                }
                let Some(value) = value else { return };
                value
            }
            Err(_) => return self.set_notice(hwnd, "누름틀 값 편집 창을 열 수 없습니다."),
        };
        let result = self.preview.borrow_mut().replace_input_field_value(version, field, &value);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 누름틀에 이 값을 적용할 수 없습니다."),
        }
    }
}

thread_local! {
    /// The 차례 made last in this session: what was asked for and the lines that went in.
    static LAST_CONTENTS: std::cell::RefCell<Option<(crate::contents_dialog::Choice, Vec<String>)>> = const { std::cell::RefCell::new(None) };
}

fn remember_contents(choice: crate::contents_dialog::Choice, entries: &[(u8, String, u32)]) {
    let lines = entries.iter().map(|(level, text, page)| crate::preview::contents_line(*level, text, *page)).collect();
    LAST_CONTENTS.with(|last| *last.borrow_mut() = Some((choice, lines)));
}

/// Jueony's question before Delete takes a 색인 표시 or a 숨은 설명 (Hangul 2024: "[색인 표시] 를
/// 지울까요?", "[숨은 설명] 을 지울까요?").
fn marked_control_question(kind: jueony_editor_native::ModifyKind) -> String {
    let what = kind.label();
    let ending = if kind == jueony_editor_native::ModifyKind::HiddenComment { "과 그 내용을" } else { "를" };
    format!("{what}{ending} 지울까요?")
}

/// The question before Backspace or Delete takes a cell's field, with the particle its name
/// takes: "상호 참조를 지울까요?", "누름틀을 지울까요?".
fn cell_field_question(label: &str) -> String {
    let closed = label.chars().last().is_some_and(|last| matches!(u32::from(last), 0xAC00..=0xD7A3) && (u32::from(last) - 0xAC00) % 28 != 0);
    format!("{label}{} 지울까요?", if closed { "을" } else { "를" })
}

/// Jueony's question before Backspace or Delete takes a 덧말 or a 차례 표식: 예 removes it.
#[cfg(not(test))]
fn ask_delete(owner: HWND, question: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO, MessageBoxW};
    let text: Vec<u16> = question.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(owner), windows::core::PCWSTR(text.as_ptr()), windows::core::w!("지우기"), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

#[cfg(test)]
fn ask_delete(_owner: HWND, _question: &str) -> bool {
    // Tests never show a message box; the answer is 아니요.
    false
}

#[cfg(test)]
mod marked_control_tests {
    use jueony_editor_native::ModifyKind;

    /// The question before Delete takes a 색인 표시 or a 숨은 설명 names it; the 숨은 설명's says its
    /// content goes too, as Hangul's 지움 takes it (12-17).
    #[test]
    fn delete_asks_about_the_index_mark_or_the_hidden_comment_by_name() {
        assert_eq!(super::marked_control_question(ModifyKind::IndexMark), "색인 표시를 지울까요?");
        assert_eq!(super::marked_control_question(ModifyKind::HiddenComment), "숨은 설명과 그 내용을 지울까요?");
    }

    /// Hangul 2024 asks "[상호 참조] 를"·"[누름틀] 을 지울까요?" before a cell's field goes (12-17).
    #[test]
    fn delete_asks_about_a_cell_field_by_name() {
        assert_eq!(super::cell_field_question("상호 참조"), "상호 참조를 지울까요?");
        assert_eq!(super::cell_field_question("누름틀"), "누름틀을 지울까요?");
        assert_eq!(super::cell_field_question("하이퍼링크"), "하이퍼링크를 지울까요?");
    }
}
