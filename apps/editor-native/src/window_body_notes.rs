use super::*;

impl WindowState {
    pub(super) fn add_note(&self, hwnd: HWND, kind: BodyNoteKind) {
        if !self.active_document_allows_cell_edit() {
            return;
        }
        if self.edited_note().is_some() || self.edited_story().is_some() {
            return self.set_notice(hwnd, "주석·머리말·꼬리말·바탕쪽 안에는 각주나 미주를 넣을 수 없습니다.");
        }
        let result = self.preview.borrow_mut().add_note(kind);
        let name = match kind { BodyNoteKind::Footnote => "각주", BodyNoteKind::Endnote => "미주" };
        match result {
            Ok(()) => {
                let _ = unsafe { SetFocus(Some(hwnd)) };
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                // Hangul 2024 takes the caret into a new note to type it.
                if self.edit_note_here(hwnd, Some(kind)) {
                    return;
                }
                // One that cannot be edited on the page opens its box.
                // A cell of a table inside a table cell too (12-18).
                let nested = self.preview.borrow().nested_cell_note_for_edit();
                if let Some(nested) = nested {
                    self.edit_nested_cell_note(hwnd, nested);
                    return;
                }
                let captured = self.preview.borrow().cell_note_for_edit();
                if let Some(captured) = captured {
                    self.edit_cell_note(hwnd, captured);
                }
            }
            Err(_) => self.set_notice(hwnd, format!("현재 본문 위치에 {name}를 넣을 수 없습니다. 본문 캐럿 위치와 문단 스타일을 확인하세요.")),
        }
    }

    /// The box of the 각주/미주 at the cell caret: its first paragraph is edited there and 확인
    /// writes it as one undo step; the caret then stands right after the mark, as after Hangul's
    /// `CloseEx`.
    pub(super) fn edit_cell_note(
        &self, hwnd: HWND,
        (version, kind, at, original): (jueony_editor_native::DocumentVersion, BodyNoteKind, jueony_editor_native::CellTextPosition, String),
    ) {
        let name = match kind { BodyNoteKind::Footnote => "각주", BodyNoteKind::Endnote => "미주" };
        let tab = self.active_document_tab();
        let edited = crate::story_dialog::edit_tracked_note_line(
            hwnd, &format!("표 칸 {name} 첫 문단 편집"), &format!("캐럿 위치의 표 칸 {name}에 적용"), &original, None,
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let edited = match edited {
            Ok((edited, _)) => edited,
            Err(_) => return self.set_notice(hwnd, format!("표 칸 {name} 편집 창을 열 수 없습니다.")),
        };
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, format!("표 칸 {name}를 열었을 때의 문서 탭이 변경되었습니다."));
        }
        let result = match edited {
            Some(edited) if self.active_document_allows_cell_edit() => self.preview.borrow_mut().apply_cell_note_text(version, at, &original, &edited),
            Some(_) => return self.set_notice(hwnd, format!("보호된 문서에서는 표 칸 {name}를 편집할 수 없습니다.")),
            None => Ok(false),
        };
        if result.is_err() {
            self.set_notice(hwnd, format!("현재 표 칸 {name}에 변경을 적용할 수 없습니다."));
        }
        self.preview.borrow_mut().leave_cell_note();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    /// [`Self::edit_cell_note`] for the 각주/미주 at the caret of a cell of a table inside a table
    /// cell (Hangul 2024, 12-18, takes the caret into a note it puts there).
    pub(super) fn edit_nested_cell_note(
        &self, hwnd: HWND,
        (version, kind, address, at, original): (
            jueony_editor_native::DocumentVersion, BodyNoteKind, jueony_editor_native::NestedCellAddress, usize, String,
        ),
    ) {
        let name = match kind { BodyNoteKind::Footnote => "각주", BodyNoteKind::Endnote => "미주" };
        let tab = self.active_document_tab();
        let edited = crate::story_dialog::edit_tracked_note_line(
            hwnd, &format!("표 칸 {name} 첫 문단 편집"), &format!("캐럿 위치의 표 칸 {name}에 적용"), &original, None,
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let edited = match edited {
            Ok((edited, _)) => edited,
            Err(_) => return self.set_notice(hwnd, format!("표 칸 {name} 편집 창을 열 수 없습니다.")),
        };
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, format!("표 칸 {name}를 열었을 때의 문서 탭이 변경되었습니다."));
        }
        let result = match edited {
            Some(edited) if self.active_document_allows_cell_edit() => {
                self.preview.borrow_mut().apply_nested_cell_note_text(version, &address, at, &original, &edited)
            }
            Some(_) => return self.set_notice(hwnd, format!("보호된 문서에서는 표 칸 {name}를 편집할 수 없습니다.")),
            None => Ok(false),
        };
        if result.is_err() {
            self.set_notice(hwnd, format!("현재 표 칸 {name}에 변경을 적용할 수 없습니다."));
        }
        self.preview.borrow_mut().leave_nested_cell_note();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    /// 표 셀 각주 보기 for a note of a cell of a table inside a table cell drawn on the page: the
    /// caret goes right after its mark and the note's box opens, as for a note put there. False
    /// when none is there (`caret_cell_only`: none in the caret's nested cell).
    pub(super) fn open_page_nested_cell_footnote(&self, hwnd: HWND, caret_cell_only: bool) -> bool {
        if !self.preview.borrow_mut().go_to_page_nested_cell_footnote(caret_cell_only) {
            return false;
        }
        let captured = self.preview.borrow().nested_cell_note_for_edit();
        let Some(captured) = captured else { return false };
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        self.edit_nested_cell_note(hwnd, captured);
        true
    }

    /// 각주/미주 모양: Hangul 2024's 주석 모양 dialog on the caret section's shapes; 설정 applies
    /// both tabs as one undo step.
    pub(super) fn note_shape_dialog(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some((footnote, endnote, section, sections)) = self.preview.borrow().note_shapes() else {
            self.set_notice(hwnd, "이 문서에서는 주석 모양을 읽을 수 없습니다.");
            return;
        };
        self.file_prompt.set(true);
        let choice = crate::note_shape_dialog::choose_note_shapes(hwnd, crate::note_shape_dialog::Start {
            footnote: footnote.clone(), endnote: endnote.clone(), sections, endnote_tab: false,
        });
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = choice else { return };
        if choice.scope == crate::note_shape_dialog::Scope::NewSection {
            // 새 구역으로: 한글처럼 캐럿에서 구역을 나누고 새 구역에 두 탭의 모양을 준다(되돌리기 한 번).
            let result = self.preview.borrow_mut().set_note_shapes_in_new_section(&choice.footnote, &choice.endnote);
            match result {
                Ok(()) => {
                    let mut view = self.view.get();
                    view.reset_scroll();
                    self.view.set(view);
                    self.set_notice(hwnd, "새 구역에 주석 모양을 적용했습니다.");
                }
                Err(_) => self.set_notice(hwnd, "현재 위치에서 구역을 나눌 수 없어 주석 모양을 적용하지 않았습니다."),
            }
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
            return;
        }
        let changes = crate::note_shape_dialog::changes(&choice, &footnote, &endnote, section, sections);
        if changes.is_empty() {
            return;
        }
        let result = self.preview.borrow_mut().set_note_shapes(&changes);
        match result {
            Ok(true) => self.set_notice(hwnd, "주석 모양을 바꿨습니다."),
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "주석 모양을 바꿀 수 없습니다. 번호 모양과 구분선 값을 확인하세요."),
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    pub(super) fn move_body_note(&self, hwnd: HWND, kind: BodyNoteKind, forward: bool) {
        self.step_note(hwnd, Some(kind), forward);
    }

    pub(super) fn view_body_endnote(&self, hwnd: HWND) {
        if self.edit_note_here(hwnd, Some(BodyNoteKind::Endnote)) {
            return;
        }
        let captured = self.preview.borrow().body_note_for_edit(BodyNoteKind::Endnote);
        let text = match captured {
            Ok(Some((_, _, text))) => text,
            Ok(None) => return self.set_notice(hwnd, "볼 본문 미주 표시 위치에 캐럿을 놓으세요."),
            Err(_) => return self.set_notice(hwnd, "현재 위치의 미주를 하나로 확인할 수 없습니다."),
        };
        let result = crate::story_dialog::inspect_text(
            hwnd, "본문 미주 첫 문단 보기", "캐럿 위치의 본문 미주", &text,
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if result.is_err() {
            self.set_notice(hwnd, "본문 미주 보기 창을 열 수 없습니다.");
        }
    }

    pub(super) fn edit_body_note(&self, hwnd: HWND, kind: BodyNoteKind) {
        // On the page; the boxes below are for a note that cannot be edited there.
        if self.edit_note_here(hwnd, Some(kind)) || !self.text_view_allowed(hwnd) {
            return;
        }
        // With a body text box selected, the footnote command opens that box's footnote.
        if kind == BodyNoteKind::Footnote && self.show_text_box_footnote(hwnd) {
            return;
        }
        let name = match kind { BodyNoteKind::Footnote => "각주", BodyNoteKind::Endnote => "미주" };
        let tab = self.active_document_tab();
        if kind == BodyNoteKind::Endnote && !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 본문 미주를 편집할 수 없습니다.");
        }
        let captured = self.preview.borrow().body_note_for_edit(kind);
        let (version, address, original) = match captured {
            Ok(Some(captured)) => captured,
            Ok(None) => return self.set_notice(hwnd, format!("편집할 본문 {name} 표시 위치에 캐럿을 놓으세요.")),
            Err(_) => return self.set_notice(hwnd, format!("현재 위치의 {name}를 하나로 확인할 수 없습니다.")),
        };
        // A note holding 글자 겹치기 or 숨은 설명 opens its box with marks, of several paragraphs
        // too (12-18), before the read-only views of plain ones.
        let marked = self.preview.borrow().marked_note_for_edit(kind);
        if let Some(marked) = marked {
            if kind == BodyNoteKind::Footnote && !self.active_document_allows_cell_edit() {
                return self.set_notice(hwnd, "보호된 문서에서는 본문 각주를 편집할 수 없습니다.");
            }
            return self.edit_marked_body_note(hwnd, kind, marked, None);
        }
        use crate::preview::ReadOnlyFootnoteDialog;
        let view = self.preview.borrow().read_only_footnote_dialog_text(version, address);
        match view {
            Some(ReadOnlyFootnoteDialog::Two(text)) => return self.view_paragraph_footnote::<2>(hwnd, version, address, &text),
            Some(ReadOnlyFootnoteDialog::Three(text)) => return self.view_paragraph_footnote::<3>(hwnd, version, address, &text),
            Some(ReadOnlyFootnoteDialog::Four(text)) => return self.view_paragraph_footnote::<4>(hwnd, version, address, &text),
            Some(ReadOnlyFootnoteDialog::Extended(text)) => return self.view_paragraph_footnote::<0>(hwnd, version, address, &text),
            None => {}
        }
        if kind == BodyNoteKind::Footnote && !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 본문 각주를 편집할 수 없습니다.");
        }
        let opened = self.open_body_note_view(version, address);
        // The box's context menu also offers 글자 겹치기 and 숨은 설명, as Hangul does in a note
        // being edited.
        let session = super::window_box_format::BoxSession::new(
            super::window_box_format::BoxStory::Note(kind), crate::preview::StoryBlockOwner::Note(address), version, &original,
        );
        let (edited, overlap) = session.run(|| crate::edit_box_conversion::with_overlap_entry(|| crate::story_dialog::edit_tracked_note_line(
            hwnd, &format!("{name} 첫 문단 편집"), &format!("선택한 본문 {name}에 적용"), &original,
            opened.as_ref().map(|view| view.range),
        )));
        let comment = crate::edit_box_conversion::take_comment_request();
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let (edited, range) = match edited {
            Ok(result) => result,
            Err(_) => return self.set_notice(hwnd, format!("한 줄의 {name} 편집 창을 열 수 없습니다.")),
        };
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, format!("본문 {name}를 열었을 때의 문서 탭이 변경되었습니다."));
        }
        // 서식 keys in the box already changed the document.
        let (version, original) = self.finish_box_format(hwnd, &session, edited.as_deref());
        if let (Some(opened), Some(range)) = (opened, range) {
            self.persist_body_note_view(opened, version, address, range);
        }
        if edited.is_none() && overlap.is_none() && comment.is_none() {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, format!("보호된 문서에서는 본문 {name}를 편집할 수 없습니다."));
        }
        let edited = edited.unwrap_or_else(|| original.clone());
        let result = self.preview.borrow_mut().apply_body_note_text(version, address, &original, &edited);
        // The block the box held stays for 편집 > 글자 바꾸기, as Hangul converts in a note.
        if let (Ok(_), Some((text, units))) = (&result, crate::edit_box_conversion::take_block()) {
            let current = self.preview.borrow().body_note_for_edit(kind).ok().flatten();
            if let Some((_, address, _)) = current {
                self.preview.borrow_mut().remember_story_block(crate::preview::StoryBlockOwner::Note(address), &text, units);
            }
        }
        if let (Some(units), true) = (overlap, result.is_ok()) {
            if matches!(result, Ok(true)) {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            return self.overlap_story_characters(hwnd, jueony_editor_native::StoryParagraph::Note(address), &edited, units);
        }
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => return self.set_notice(hwnd, format!("현재 {name}에 변경을 적용할 수 없습니다.")),
        }
        if let Some(units) = comment {
            self.hidden_comment_from_box(hwnd, jueony_editor_native::StoryParagraph::Note(address), &edited, units);
        }
    }

    /// A 각주/미주 whose paragraph holds 글자 겹치기 or 숨은 설명 (Hangul 2024 edits it with the
    /// caret on each side of every one, 12-17): the note box opens with a mark where each stands
    /// (￼ for 글자 겹치기, ⓘ for 숨은 설명). Text typed around the marks goes in around them, a mark
    /// taken out takes its control away, and the box's 글자 겹치기 and 숨은 설명 items work on it as
    /// in a 머리말 holding them. A note of several paragraphs holding them opens a box of a line a
    /// paragraph, where Enter splits a paragraph and a line break taken out joins two (12-18). `caret` (a byte of the box's
    /// text) is where the caret starts, as after a 숨은 설명's screen closes.
    pub(super) fn edit_marked_body_note(
        &self, hwnd: HWND, kind: BodyNoteKind,
        (version, address, original): (jueony_editor_native::DocumentVersion, jueony_editor_native::note_editing::BodyNoteAddress, String),
        caret: Option<usize>,
    ) {
        let name = match kind { BodyNoteKind::Footnote => "각주", BodyNoteKind::Endnote => "미주" };
        let tab = self.active_document_tab();
        // One paragraph too: Enter splits it there, as Hangul 2024 splits a note holding a 숨은
        // 설명 (12-18), so the box takes line breaks.
        let (edited, overlap) = crate::edit_box_conversion::with_overlap_entry(|| {
            crate::story_dialog::edit_story_lines(
                hwnd, &format!("{name} 편집"), "문단마다 한 줄입니다. Enter로 문단을 나눕니다.", &original, caret,
            ).map(|edited| (edited, None::<(usize, usize)>))
        });
        let comment = crate::edit_box_conversion::take_comment_request();
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Ok((edited, _)) = edited else {
            return self.set_notice(hwnd, format!("한 줄의 {name} 편집 창을 열 수 없습니다."));
        };
        if self.active_document_tab() != tab || self.preview.borrow().marked_note_for_edit(kind) != Some((version, address, original.clone())) {
            return self.set_notice(hwnd, format!("본문 {name}를 열었을 때의 문서 탭이 변경되었습니다."));
        }
        if let Some(edited) = &edited {
            if !self.active_document_allows_cell_edit() {
                return self.set_notice(hwnd, format!("보호된 문서에서는 본문 {name}를 편집할 수 없습니다."));
            }
            let result = self.preview.borrow_mut().apply_marked_note_text(version, address, &original, edited);
            match result {
                Ok(true) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Ok(false) => {}
                Err(_) => {
                    return self.set_notice(hwnd, format!(
                        "{name} 번호 앞에는 글을 넣을 수 없습니다. {}", crate::edit_box_conversion::MARKED_BOX_REFUSED
                    ));
                }
            }
        }
        // The box's block names its line, the paragraph asked about.
        let text = edited.as_deref().unwrap_or(&original);
        let line = |units| crate::edit_box_conversion::box_line(text, units).map(|(paragraph, line, units)| {
            (jueony_editor_native::StoryParagraph::Note(jueony_editor_native::note_editing::BodyNoteAddress { paragraph, ..address }), line, units)
        });
        if let Some(units) = overlap {
            match line(units) {
                Some((story, line, units)) => self.overlap_marked_story(hwnd, story, line, units),
                None => self.set_notice(hwnd, "여러 문단에 걸친 블록에는 글자 겹치기를 넣을 수 없습니다."),
            }
        }
        if let Some(units) = comment {
            match line(units) {
                Some((story, line, units)) => self.hidden_comment_from_box(hwnd, story, line, units),
                None => self.set_notice(hwnd, "블록을 잡은 동안에는 숨은 설명을 넣을 수 없습니다."),
            }
        }
    }
}
