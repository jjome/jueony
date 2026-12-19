use super::*;

impl WindowState {
    pub(super) fn edit_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind) {
        // Hangul edits it on the page; the text boxes below stay for what its screen cannot show.
        if self.edit_shown_header_footer(hwnd, kind) {
            return;
        }
        let captured = self.preview.borrow().header_footer_for_edit(kind);
        let (version, address, original) = match captured {
            Ok(Some(captured)) => captured,
            Ok(None) => return self.set_notice(hwnd, "현재 쪽에는 편집할 머리말 또는 꼬리말이 없습니다."),
            Err(DocumentError::Unsupported) if self.edit_overlap_header_footer(hwnd, kind, None) => return,
            Err(DocumentError::Unsupported) if self.view_two_paragraph_header_footer(hwnd, kind) => return,
            Err(DocumentError::Unsupported) if self.view_paragraph_header_footer(hwnd, kind) => return,
            Err(_) => return self.set_notice(hwnd, "현재 머리말·꼬리말의 구조를 편집할 수 없습니다."),
        };
        let owner = self.preview.borrow().story_view_owner();
        let restored = self.restored_story_selection(address);
        // Hangul types header and footer text on the page itself: a one-line header gets an
        // editor laid over its band; longer ones keep the separate editor.
        let band = (!original.contains('\n'))
            .then(|| self.header_band_screen_rect(hwnd, kind == HeaderFooterKind::Footer)).flatten();
        let session = super::window_box_format::BoxSession::new(
            super::window_box_format::BoxStory::HeaderFooter(kind), crate::preview::StoryBlockOwner::HeaderFooter(address), version, &original,
        );
        // The box's context menu also offers 글자 겹치기, as Hangul does in a header being edited.
        let (shown, overlap) = session.run(|| crate::edit_box_conversion::with_overlap_entry(|| match band {
            Some((rect, zoom)) => {
                let font = (10.0 * 96.0 / 72.0 * zoom).round() as i32;
                // The box on the page keeps the header's selection between visits too (G099);
                // without one the caret starts before the header's first character, as in the
                // separate box, so a key typed first does not replace the whole header. Hangul
                // 2024 does the same (12-19, a private COM instance: 머리말 on a page whose
                // one-line 머리말 was left with the caret at its end puts the caret at position 0
                // with nothing selected, and a letter typed then goes in front).
                let kept = restored.and_then(|selection| {
                    crate::story_dialog::byte_selection_units(&original, (selection.anchor, selection.focus))
                });
                let caret = kept.is_none().then_some(0);
                let (edited, units) = crate::inplace_editor::edit_in_place_tracked(hwnd, rect, &original, font, caret, kept);
                Ok((edited, crate::story_dialog::utf16_selection(&original, units)))
            }
            None => edit_story_text(hwnd, kind, address.pages, &original,
                restored.map(|selection| (selection.anchor, selection.focus))),
        }));
        let comment = crate::edit_box_conversion::take_comment_request();
        let (edited, range) = match shown {
            Ok(result) => result,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        // 서식 keys in the box already changed the document.
        let (version, original) = self.finish_box_format(hwnd, &session, edited.as_deref());
        let current = self.preview.borrow();
        let same_target = Arc::ptr_eq(&owner, &current.story_view_owner())
            && current.header_footer_for_edit(kind).ok().flatten().is_some_and(|(found_version, found_owner, found_text)| {
                found_version == version && found_owner == address && found_text == original
            });
        drop(current);
        if !same_target {
            return self.set_notice(hwnd, "머리말·꼬리말 편집 대상이 변경되었습니다.");
        }
        let restored = restored.filter(|selection| self.restored_story_selection(address) == Some(*selection));
        if edited.as_ref() == Some(&original) {
            if let Some(range) = range {
                self.persist_story_selection(address, range, restored.map(|selection| selection.body_return));
            }
        }
        let result = edited.as_ref().map(|edited| {
            self.preview.borrow_mut().apply_header_footer_text(version, address, &original, edited)
        }).unwrap_or(Ok(false));
        let story_text = edited.clone().unwrap_or_else(|| original.clone());
        let overlap = overlap.filter(|_| result.is_ok());
        let comment = comment.filter(|_| result.is_ok());
        if let Some(selection) = restored {
            if result.is_ok() {
                self.preview.borrow_mut().return_from_story(selection.body_return);
                self.sync_active_tsf(&mut self.preview.borrow_mut());
            }
        }
        // The block the box held stays for 편집 > 글자 바꾸기, as Hangul converts in a header.
        let block = crate::edit_box_conversion::take_block().filter(|_| edited.is_some() && result.is_ok());
        if let Some((text, units)) = block {
            let current = self.preview.borrow().header_footer_for_edit(kind).ok().flatten();
            if let Some((_, address, _)) = current {
                self.preview.borrow_mut().remember_story_block(crate::preview::StoryBlockOwner::HeaderFooter(address), &text, units);
            }
        }
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 머리말·꼬리말에 변경을 적용할 수 없습니다."),
        }
        if let Some(units) = overlap {
            let story = jueony_editor_native::StoryParagraph::HeaderFooter { owner: address, paragraph: 0 };
            self.overlap_story_characters(hwnd, story, &story_text, units);
        }
        if let Some(units) = comment {
            let story = jueony_editor_native::StoryParagraph::HeaderFooter { owner: address, paragraph: 0 };
            self.hidden_comment_from_box(hwnd, story, &story_text, units);
        }
    }

    /// A one-paragraph 머리말/꼬리말 holding 글자 겹치기 (Hangul 2024 edits it on the page, the
    /// caret standing on each side of every overlap, 12-17): the same box opens with a mark (￼)
    /// where each one stands. Text typed around the marks goes in around them, a mark taken out
    /// takes its 글자 겹치기 away, and the box's 글자 겹치기 item over a mark (or right after one)
    /// opens its 고치기. A 숨은 설명 there shows as ⓘ the same way (12-17); the box's 숨은 설명 item
    /// over that mark opens its editing screen. True when the header was one of these.
    ///
    /// A header of several paragraphs holding them (Hangul 2024 edits it on the page too, 12-18)
    /// opens a box of a line a paragraph; Enter there splits a paragraph and a line break taken out joins two (12-18). `caret` (a
    /// byte of the box's text) is where the caret starts, as after a 숨은 설명's screen closes.
    pub(super) fn edit_overlap_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind, caret: Option<usize>) -> bool {
        let Some((version, address, original)) = self.preview.borrow().overlap_header_footer_for_edit(kind) else { return false };
        let lines = original.contains('\n');
        let band = (!lines).then(|| self.header_band_screen_rect(hwnd, kind == HeaderFooterKind::Footer)).flatten();
        let units = caret.and_then(|byte| original.get(..byte)).map(|before| before.encode_utf16().count());
        // Enter in the one-line box on the page splits the paragraph there, as Hangul 2024 does
        // (12-18); the box of a line a paragraph then opens with the caret after the break.
        let split = std::cell::Cell::new(None);
        let (shown, overlap) = crate::edit_box_conversion::with_overlap_entry(|| match band {
            Some((rect, zoom)) => {
                let font = (10.0 * 96.0 / 72.0 * zoom).round() as i32;
                let (edited, caret) = crate::inplace_editor::edit_in_place_splitting(hwnd, rect, &original, font, units);
                split.set(caret);
                Ok(edited)
            }
            None => {
                let (title, label) = match kind {
                    HeaderFooterKind::Header => ("머리말 편집", "문단마다 한 줄입니다. Enter로 문단을 나눕니다."),
                    HeaderFooterKind::Footer => ("꼬리말 편집", "문단마다 한 줄입니다. Enter로 문단을 나눕니다."),
                };
                crate::story_dialog::edit_story_lines(hwnd, title, label, &original, caret)
            }
        });
        let comment = crate::edit_box_conversion::take_comment_request();
        let edited = match shown {
            Ok(edited) => edited,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        if self.preview.borrow().overlap_header_footer_for_edit(kind) != Some((version, address, original.clone())) {
            self.set_notice(hwnd, "머리말·꼬리말 편집 대상이 변경되었습니다.");
            return true;
        }
        if let Some(edited) = &edited {
            let result = self.preview.borrow_mut().apply_overlap_header_footer_text(version, address, &original, edited);
            match result {
                Ok(true) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                    // Enter split the one-line box: editing goes on after the break.
                    if let Some(units) = split.get() {
                        let byte = edited.char_indices().map(|(byte, _)| byte).chain([edited.len()])
                            .find(|&byte| edited[..byte].encode_utf16().count() == units);
                        self.edit_overlap_header_footer(hwnd, kind, byte);
                        return true;
                    }
                }
                Ok(false) => {}
                Err(_) => {
                    self.set_notice(hwnd, crate::edit_box_conversion::MARKED_BOX_REFUSED);
                    return true;
                }
            }
        }
        // The box's block names its line, the paragraph asked about.
        let text = edited.as_deref().unwrap_or(&original);
        let line = |units| crate::edit_box_conversion::box_line(text, units).map(|(paragraph, line, units)| {
            (jueony_editor_native::StoryParagraph::HeaderFooter { owner: address, paragraph }, line, units)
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
        true
    }

    /// 머리말/꼬리말 창을 열고 고른 머리말이나 꼬리말을 만든다. `edit_existing`이면(Ctrl+N,H)
    /// 한글처럼 그 자리에 이미 있는 것을 편집하러 들어간다.
    pub(super) fn create_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind, edit_existing: bool) {
        if !self.finish_hidden_comment_screen(hwnd) {
            return;
        }
        let target = self.preview.borrow().header_footer_target();
        // Hangul's 머리말/꼬리말 dialog, which can also switch between header and footer.
        let Some((kind, pages, template)) = crate::header_footer_dialog::choose_header_footer(hwnd, kind) else { return };
        let name = match kind { HeaderFooterKind::Header => "머리말", HeaderFooterKind::Footer => "꼬리말" };
        let mut created = self.preview.borrow_mut().create_header_footer(target, kind, pages, template);
        // A section holding more than plain text still takes one, edited on the page.
        if created.is_err() && created != Err(DocumentError::HeaderFooterAlreadyDeclared) {
            created = self.preview.borrow_mut().create_story_header_footer(target.1, kind, pages, template).map(drop);
        }
        match created {
            Ok(()) => {
                self.set_notice(hwnd, format!("{name}을 만들었습니다."));
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                // Hangul moves straight into the new header or footer to type its text.
                if !self.edit_section_header_footer(hwnd, target.1, kind, pages) && template == jueony_editor_native::HeaderFooterTemplate::Empty {
                    self.edit_header_footer(hwnd, kind);
                }
            }
            Err(DocumentError::HeaderFooterAlreadyDeclared) if edit_existing => {
                if !self.edit_section_header_footer(hwnd, target.1, kind, pages) {
                    self.edit_header_footer(hwnd, kind);
                }
            }
            Err(DocumentError::HeaderFooterAlreadyDeclared) => self.set_notice(hwnd, format!("현재 구역에 {name}이 이미 있습니다.")),
            Err(_) => self.set_notice(hwnd, format!("현재 구역에 {name}을 만들 수 없습니다.")),
        }
    }

    pub(super) fn format_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind, format: StoryFormat) {
        let (action, already) = match format {
            StoryFormat::Center => ("가운데 정렬할까요?", "이미 가운데 정렬되어 있습니다."),
            StoryFormat::Bold => ("굵게 표시할까요?", "이미 굵게 표시되어 있습니다."),
        };
        let target = self.preview.borrow().header_footer_for_format(kind);
        let Ok(Some(target)) = target else {
            return self.set_notice(hwnd, "현재 쪽에는 서식을 적용할 단순 머리말 또는 꼬리말이 없습니다.");
        };
        let name = match kind { HeaderFooterKind::Header => "머리말", HeaderFooterKind::Footer => "꼬리말" };
        let pages = match target.address.pages {
            HeaderFooterPages::All => "모든 쪽",
            HeaderFooterPages::Odd => "홀수 쪽",
            HeaderFooterPages::Even => "짝수 쪽",
        };
        let section = target.address.anchor.section + 1;
        let question: Vec<_> = format!("{section}구역의 {pages} {name} 문단을 {action} 이 정의를 이어받는 쪽에도 반영됩니다.")
            .encode_utf16().chain([0]).collect();
        let confirmed = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("머리말·꼬리말 서식"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        } == IDYES;
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if !confirmed {
            return;
        }
        let result = match format {
            StoryFormat::Center => self.preview.borrow_mut().center_header_footer(target),
            StoryFormat::Bold => self.preview.borrow_mut().bold_header_footer(target),
        };
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, already),
            Err(_) => self.set_notice(hwnd, "현재 머리말·꼬리말에 서식을 적용할 수 없습니다."),
        }
    }

    pub(super) fn delete_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind) {
        let target = self.preview.borrow().header_footer_for_deletion(kind);
        let Ok(Some(target)) = target else {
            return self.set_notice(hwnd, "삭제하려면 정의가 있는 구역의 쪽을 표시하세요. 상속된 머리말·꼬리말은 이 위치에서 삭제할 수 없습니다.");
        };
        let name = match kind { HeaderFooterKind::Header => "머리말", HeaderFooterKind::Footer => "꼬리말" };
        let pages = match target.address.pages {
            HeaderFooterPages::All => "모든 쪽",
            HeaderFooterPages::Odd => "홀수 쪽",
            HeaderFooterPages::Even => "짝수 쪽",
        };
        let section = target.address.anchor.section + 1;
        let question: Vec<_> = format!("{section}구역의 {pages} {name} 정의를 삭제할까요? 이 정의를 이어받는 쪽에도 반영됩니다.")
            .encode_utf16().chain([0]).collect();
        let confirmed = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("머리말·꼬리말 삭제"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
        } == IDYES;
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if !confirmed {
            return;
        }
        let result = self.preview.borrow_mut().delete_header_footer(target);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "현재 머리말·꼬리말 정의를 삭제할 수 없습니다."),
        }
    }
}
