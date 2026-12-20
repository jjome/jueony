use super::*;

impl WindowState {
    pub(super) fn route_find_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_L, VK_MENU, VK_Q};
        use windows::Win32::UI::WindowsAndMessaging::{WM_KEYUP, WM_SYSKEYDOWN};

        let key = message.wParam.0 as u16;
        if !matches!(message.message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN) {
            return false;
        }
        if message.hwnd != hwnd || message.message == WM_SYSKEYDOWN {
            self.find_prefix.set(None);
            return false;
        }
        let control = pressed(VK_CONTROL.0);
        let modified = pressed(VK_SHIFT.0) || pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0;
        let starts = control && !modified && key == VK_Q.0;
        let repeat_search = control && !modified && key == VK_L.0;
        if self.find_prefix.get().is_none() && !starts && !repeat_search {
            return false;
        }
        if !self.canvas_context_ready(hwnd) || self.file_prompt.get() || self.paint_error.get().is_some()
            || !self.document_read_input_ready()
        {
            self.find_prefix.set(None);
            return false;
        }
        let Some(version) = self.preview.try_borrow().ok().map(|preview| preview.document_version()) else {
            self.find_prefix.set(None);
            return false;
        };
        let epoch = self.manual_model_tab_epoch.get();
        let repeated = message.lParam.0 & PREVIOUS_KEY_STATE != 0;
        let prefix = self.find_prefix.take();
        if let Some(prefix) = prefix.filter(|p| p.epoch == epoch && p.version == version) {
            if message.message == WM_KEYUP {
                if prefix.suffix == Some(key) {
                    if !control && !modified {
                        if key == VK_L.0 {
                            self.repeat_document_find(hwnd, true);
                        } else {
                            let command = if key == VK_F.0 { MenuCommand::Find } else { MenuCommand::Replace };
                            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                        }
                    }
                    return true;
                }
                self.find_prefix.set(Some(prefix));
                return false;
            }
            if prefix.suffix == Some(key) && repeated {
                self.find_prefix.set(Some(prefix));
                return true;
            }
            let timely = if message.time == 0 || prefix.time == 0 {
                prefix.started.elapsed() < std::time::Duration::from_millis(500)
            } else {
                message.time.wrapping_sub(prefix.time) < 500
            };
            if prefix.suffix.is_none() && timely {
                if starts && repeated {
                    self.find_prefix.set(Some(prefix));
                    return true;
                }
                if !control && !modified && !repeated && [VK_F.0, VK_A.0, VK_L.0].contains(&key) {
                    self.find_prefix.set(Some(FindPrefix { suffix: Some(key), ..prefix }));
                    return true;
                }
            }
        }
        if message.message != WM_KEYDOWN {
            return false;
        }
        if starts {
            if !repeated {
                self.find_prefix.set(Some(FindPrefix {
                    epoch, version, time: message.time, started: Instant::now(), suffix: None,
                }));
            }
            return true;
        }
        if repeat_search {
            if !repeated {
                self.repeat_document_find(hwnd, false);
            }
            return true;
        }
        false
    }

    pub(super) fn repeat_document_find(&self, hwnd: HWND, reverse: bool) {
        if !self.find_input_ready(hwnd) { return; }
        // After 찾아가기 the keys go on to the next such place, as Hangul's 다시 찾기 does.
        if super::window_story_tools::repeats_go_to() {
            return self.browse_place(hwnd, !reverse);
        }
        self.finish_box_editor(hwnd);
        if !self.leave_screen_to_search(hwnd) {
            return;
        }
        let mut inputs = self.find_inputs.borrow_mut();
        let Some((document, mut direction)) = inputs.last_search else { return; };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return; };
        if preview.document_version().document != document || (inputs.query.is_empty() && !crate::find_formats::active())
            || preview.has_read_only_direct_objects() || preview.has_read_only_body_span()
        {
            return;
        }
        if reverse {
            direction = match direction {
                FindDirection::Forward => FindDirection::Backward,
                FindDirection::Backward => FindDirection::Forward,
            };
            inputs.last_search = Some((document, direction));
        }
        jueony_editor_native::search::install_hanja_reader(crate::hanja::reading);
        preview.go_on_from_entered_place(inputs.scope, &inputs.query);
        let bounds = jueony_editor_native::search::with_search_options(crate::find_dialog::last_options(), || {
            preview.find_in_scope(inputs.scope, &inputs.query, direction)
        });
        drop(inputs);
        self.finish_find(hwnd, preview, bounds);
        // With no dialog in front the words found in a memo or a caption open there at once.
        let searching = self.find_dialog_is_open();
        if !self.open_found_memo(hwnd, !searching) && !searching {
            use jueony_editor_native::story_edits::StoryKind;
            let in_caption = self.preview.try_borrow().is_ok_and(|preview| matches!(preview.found_story(), Some((StoryKind::Caption, ..))));
            if in_caption {
                self.enter_found_story(hwnd);
            }
        }
    }

    /// 다시 찾기 on the screen of a story of the document that was searched: the screen closes as its
    /// 닫기 does and the search goes on in the document. False when it cannot close now.
    fn leave_screen_to_search(&self, hwnd: HWND) -> bool {
        if !self.hidden_comment_screen_open() {
            return true;
        }
        let Some((searched, _)) = self.find_inputs.borrow().last_search else { return true };
        let shown = self.preview.try_borrow().ok().map(|preview| preview.document_version().document);
        let waiting = self.waiting_document(|preview| preview.document_version().document);
        shown == Some(searched) || waiting != Some(searched) || self.close_hidden_comment_screen(hwnd)
    }

    /// The box of the memo the search stopped in, with the words found marked; with `focus` it is
    /// typed in. False when the search stopped elsewhere or the box cannot open.
    fn open_found_memo(&self, hwnd: HWND, focus: bool) -> bool {
        use jueony_editor_native::story_edits::StoryKind;
        let found = self.preview.try_borrow().ok().and_then(|preview| {
            let (kind, place, bytes) = preview.found_story()?;
            if kind != StoryKind::Memo {
                return None;
            }
            preview.keep_entered_place(&place, &bytes);
            preview.memo_of_story(&place, &bytes)
        });
        found.is_some_and(|(memo, units)| self.show_found_memo(hwnd, &memo, units, focus))
    }

    pub(super) fn route_find_dialog(&self, message: &MSG) -> bool {
        let window = self.find_dialog.try_borrow().ok().and_then(|slot| slot.as_ref()?.window());
        // The native dialog may synchronously send the owner an action or close notification.
        window.is_some_and(|window| unsafe { IsDialogMessageW(window, message) }.as_bool())
    }

    pub(super) fn open_find_dialog(&self, hwnd: HWND, mode: FindDialogMode) {
        if self.file_prompt.get() || !self.find_input_ready(hwnd) {
            return;
        }
        let same_dialog = self.find_dialog.try_borrow().ok().and_then(|slot| {
            slot.as_ref().filter(|dialog| dialog.mode() == mode)?.window()
        });
        if let Some(window) = same_dialog {
            use windows::Win32::UI::{
                Controls::edt1,
                Input::KeyboardAndMouse::{GetActiveWindow, IsWindowEnabled},
                WindowsAndMessaging::{GW_OWNER, GetDlgItem, GetWindow, IsChild},
            };

            unsafe {
                if GetWindow(window, GW_OWNER).ok() != Some(hwnd)
                    || !IsWindowEnabled(hwnd).as_bool() || !IsWindowEnabled(window).as_bool()
                {
                    return;
                }
                let active = GetActiveWindow();
                if active == hwnd {
                    let _ = SetActiveWindow(window);
                }
                if GetActiveWindow() == window && !IsChild(window, GetFocus()).as_bool()
                    && let Ok(field) = GetDlgItem(Some(window), edt1 as i32)
                    && IsWindowEnabled(field).as_bool()
                {
                    let _ = SetFocus(Some(field));
                }
            }
            return;
        }
        if !self.close_find_dialog() {
            self.set_notice(hwnd, "이전 찾기 대화상자를 닫지 못했습니다.");
            return;
        }
        self.cancel_text_drag(hwnd);
        self.preview.borrow_mut().clear_cell_search();
        let inputs = self.find_inputs.borrow().clone();
        {
            let preview = self.preview.borrow();
            crate::find_formats::offer(preview.used_font_names(), preview.document_styles());
        }
        match FindDialog::open(hwnd, mode, &inputs.query, &inputs.replacement) {
            Ok(dialog) => {
                dialog.set_scope(inputs.scope);
                *self.find_dialog.borrow_mut() = Some(dialog);
            }
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    /// A closed dialog keeps its slot until the next open, so only a live window counts.
    /// A slot that is borrowed elsewhere is treated as open.
    pub(super) fn find_dialog_is_open(&self) -> bool {
        self.find_dialog.try_borrow().map_or(true, |slot| slot.as_ref().and_then(FindDialog::window).is_some())
    }

    pub(super) fn close_find_dialog(&self) -> bool {
        let closed = self.find_dialog.try_borrow().is_ok_and(|slot| {
            slot.as_ref().is_none_or(|dialog| dialog.close().is_ok())
        });
        if closed {
            if let Ok(mut preview) = self.preview.try_borrow_mut() {
                preview.hide_cell_search_highlight();
            }
        }
        closed
    }

    /// The search ends in a 머리말/꼬리말, 바탕쪽, 글상자, 캡션, 숨은 설명 or note: its editing screen opens with
    /// the found text selected, as Hangul leaves the caret there. A memo's box takes the keys.
    pub(super) fn enter_found_story(&self, hwnd: HWND) {
        use jueony_editor_native::note_editing::BodyNoteKind;
        use jueony_editor_native::{CommentParagraph, EditedStory, HiddenCommentAddress, Paragraph};
        use jueony_editor_native::story_edits::StoryKind;
        if self.file_prompt.get() || !self.active_document_allows_cell_edit() {
            return;
        }
        let Some((kind, place, bytes)) = self.preview.try_borrow().ok().and_then(|preview| preview.found_story()) else { return };
        if kind == StoryKind::Memo {
            self.open_found_memo(hwnd, true);
            return;
        }
        let caption = match kind {
            StoryKind::Caption => self.preview.try_borrow().ok().and_then(|preview| preview.caption_of_story(&place)),
            _ => None,
        };
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            preview.keep_entered_place(&place, &bytes);
            preview.clear_cell_search();
        }
        let anchor = Paragraph { section: place.section, index: place.root };
        let index = match place.steps.last() {
            // What stands in a table or box on the screen is found again there.
            Some(step) if place.steps.len() == 1 || caption.is_some() => step.2,
            None if place.master.is_some() => place.root,
            _ => return,
        };
        let control = place.steps.first().map_or(0, |step| step.0);
        let opened = match kind {
            // The search chose the box already.
            StoryKind::TextBox => self.open_chosen_text_box(hwnd),
            StoryKind::Caption => {
                let opened = caption.is_some_and(|caption| self.open_text_box_screen(hwnd, caption, None));
                if !opened {
                    self.set_notice(hwnd, "이 캡션의 편집 화면을 열 수 없습니다.");
                }
                opened
            }
            StoryKind::MasterPage => place.master.is_some_and(|master| {
                self.open_story_screen(hwnd, EditedStory::MasterPage { section: place.section, index: master })
            }),
            StoryKind::Header | StoryKind::Footer => {
                let stories = self.preview.borrow().document_stories();
                stories.header_footers.into_iter().find(|story| story.anchor == anchor && story.control == control)
                    .is_some_and(|story| self.open_story_screen(hwnd, EditedStory::HeaderFooter(story)))
            }
            StoryKind::HiddenComment => {
                let found = self.preview.borrow().body_control_byte(anchor, control);
                found.is_some_and(|byte| self.open_hidden_comment_screen_at(hwnd, HiddenCommentAddress {
                    paragraph: CommentParagraph::Body(anchor), control, byte,
                }))
            }
            StoryKind::Footnote | StoryKind::Endnote if self.open_note_screen(hwnd, &jueony_editor_native::annotations::ControlPlace {
                paragraph: CommentParagraph::Body(anchor), control,
            }, None) => true,
            StoryKind::Footnote | StoryKind::Endnote => {
                let stands = self.preview.borrow_mut().stand_at_control(anchor, control);
                if stands {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.edit_body_note(hwnd, if kind == StoryKind::Footnote { BodyNoteKind::Footnote } else { BodyNoteKind::Endnote });
                }
                return;
            }
            _ => false,
        };
        if !opened {
            return;
        }
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let bounds = preview.select_screen_text(index, bytes);
        self.finish_find(hwnd, preview, bounds);
    }

    pub(super) fn find_input_ready(&self, hwnd: HWND) -> bool {
        if self.tsf_is_composing() {
            self.set_notice(hwnd, "한글 조합을 마친 뒤 찾기나 바꾸기를 실행하세요.");
            return false;
        }
        self.drain_tsf(hwnd, false) && !self.tsf_is_composing()
    }

    pub(super) fn find_notification(&self, hwnd: HWND, message: u32, lparam: LPARAM) -> bool {
        let event = self.find_dialog.try_borrow().ok().and_then(|slot| {
            let dialog = slot.as_ref()?;
            dialog.notification(message, lparam).map(|event| (event, dialog.scope(), dialog.options()))
        });
        let Some((event, scope, options)) = event else { return false };
        if !matches!(event, FindDialogEvent::Closed) {
            super::window_story_tools::let_go_to_go();
        }
        jueony_editor_native::search::install_hanja_reader(crate::hanja::reading);
        if matches!(event, FindDialogEvent::Closed) {
            if let Ok(mut preview) = self.preview.try_borrow_mut() {
                preview.hide_cell_search_highlight();
                invalidate(hwnd);
            }
            self.enter_found_story(hwnd);
            return true;
        }
        if self.file_prompt.get() {
            return true;
        }
        if !self.find_input_ready(hwnd) {
            return true;
        }
        self.cancel_text_drag(hwnd);
        // The box of a memo found before closes; what was typed there goes in first.
        self.finish_box_editor(hwnd);
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return true };
        let mut inputs = self.find_inputs.borrow_mut();
        let document = preview.document_version().document;
        let bounds = jueony_editor_native::search::with_search_options(options, || match event {
            FindDialogEvent::Find { query, direction } => {
                inputs.last_search = Some((document, direction));
                inputs.query = query;
                inputs.scope = scope;
                preview.find_in_scope(scope, &inputs.query, direction)
            }
            FindDialogEvent::Replace { query, replacement } => {
                *inputs = FindInputs { query, replacement, scope, last_search: Some((document, FindDirection::Forward)) };
                preview.replace_in_scope(scope, &inputs.query, &inputs.replacement)
            }
            FindDialogEvent::ReplaceAll { query, replacement } => {
                *inputs = FindInputs { query, replacement, scope, last_search: Some((document, FindDirection::Forward)) };
                preview.replace_all_in_scope(scope, &inputs.query, &inputs.replacement);
                None
            }
            FindDialogEvent::InvalidText => {
                preview.show_notice("찾거나 바꿀 문구를 확인하세요.");
                None
            }
            FindDialogEvent::Closed => None,
        });
        drop(inputs);
        self.finish_find(hwnd, preview, bounds);
        self.open_found_memo(hwnd, false);
        true
    }

    pub(super) fn finish_find(&self, hwnd: HWND, mut preview: std::cell::RefMut<'_, Preview>, bounds: Option<[BodyCaretRect; 2]>) {
        self.sync_active_tsf(&mut preview);
        let page_index = preview.page().map(|page| page.index);
        drop(preview);
        if let (Some(bounds), Some(page_index)) = (bounds, page_index) {
            self.reveal_search_match(hwnd, page_index, bounds);
        }
        invalidate(hwnd);
    }

    pub(super) fn reveal_search_match(&self, hwnd: HWND, page_index: u32, bounds: [BodyCaretRect; 2]) {
        if self.reveal_at_this_zoom(hwnd, page_index, &bounds) {
            return;
        }
        self.change_view(hwnd, |view, width, height, sheet| {
            let page = view.page(width, height, sheet);
            let clipped = bounds.iter().filter(|bound| bound.page_index == page_index).any(|bound| {
                let x = page.left + bound.x as f32 * page.zoom;
                let top = page.top + bound.y as f32 * page.zoom;
                let bottom = top + bound.height as f32 * page.zoom;
                x < 0.0 || x >= width || top < 0.0 || bottom > height - crate::hangul_chrome::bottom_height()
            });
            if clipped {
                *view = View::fit();
            }
        });
    }
}
