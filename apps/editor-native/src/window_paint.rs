use super::*;

impl WindowState {
    pub(super) fn publish_tsf_viewport(&self, hwnd: HWND, size: D2D_SIZE_U, dpi: u32, carets: Vec<DrawnCaret>) {
        if let Ok(tsf) = self.tsf.try_borrow() {
            if let Some(tsf) = tsf.as_ref() {
                if let Some((client, viewport)) = viewport_in_screen(hwnd, size, dpi, self.document_client_left(hwnd)).and_then(|client| {
                    let top = client.top.checked_add(i32::try_from(self.tab_height.get()).ok()?)?;
                    (top < client.bottom).then_some((client, RECT { top, ..client }))
                }) {
                    let screen = carets.into_iter().filter_map(|caret| {
                        let mut caret = screen_caret(caret, client, dpi)?;
                        caret.clipped |= caret.screen.top < viewport.top;
                        Some(caret)
                    }).collect();
                    if tsf.update_geometry(viewport, screen).is_err() {
                        let _ = tsf.clear_geometry();
                    }
                } else {
                    let _ = tsf.clear_geometry();
                }
            }
        }
    }

    pub(super) fn paint(&self, hwnd: HWND) {
        self.group_paint_frame.set(None);
        self.rectangle_caret_painted.set(false);
        if let Ok(preview) = self.preview.try_borrow() {
            preview.record_painted_object_owners(None);
        }
        let tiles = self.page_tiles(hwnd);
        let painted_object_owners = RefCell::new(crate::render::PaintedObjectOwners::default());
        let mut paint = PAINTSTRUCT::default();
        unsafe { BeginPaint(hwnd, &mut paint) };
        if let (Some(surface), Some(size)) = (client_size(hwnd), self.document_client_size(hwnd)) {
            let dpi = dpi(hwnd);
            let focused = unsafe { GetFocus() } == hwnd;
            if let (Ok(mut renderer), Ok(preview)) = (self.renderer.try_borrow_mut(), self.preview.try_borrow()) {
                let cell_view = preview.cell_view_active();
                let (cell_caret, cell_block) = preview.cell_view_overlay();
                // A 칸 단위 블록 (F4) is shaded like a cell block.
                let column_rect = preview.column_block_rect();
                let cell_block = column_rect.as_ref().map_or(cell_block, std::slice::from_ref);
                let picture = preview.picture_selection_bounds();
                let pending_mixed = preview.pending_mixed_object_restore();
                let pending_direct = preview.pending_direct_object_triple();
                let restore_scope = (pending_mixed || pending_direct).then(|| self.mixed_restore_frame_scope(&preview)).flatten();
                if ((pending_mixed || pending_direct) && restore_scope.is_none())
                    || (preview.mixed_object_owners().is_some() && !self.document_view.try_borrow().is_ok_and(|binding| {
                        self.picture_pair_binding_is_current(&preview, binding.as_ref())
                    }))
                {
                    preview.clear_mixed_object_focus();
                }
                let picture_pair = preview.picture_pair_highlights().or_else(|| preview.mixed_object_highlights());
                let direct_scope = preview.direct_object_triple_active()
                    .then(|| self.mixed_restore_frame_scope(&preview)).flatten();
                let direct_objects = direct_scope.as_ref().and_then(|(tab, workspace, source)| {
                    preview.direct_object_highlight((*tab, *workspace, source.generation))
                });
                if preview.direct_object_triple_active() && direct_objects.is_none() {
                    preview.clear_mixed_object_focus();
                }
                let direct_highlight = direct_objects.is_some();
                let snapshot = (!cell_view && picture.is_none() && picture_pair.is_none() && !direct_highlight && !pending_direct)
                    .then(|| preview.tsf_text_snapshot().ok()).flatten();
                let composing = self.tsf_is_composing();
                let preedit = snapshot.and_then(|snapshot| {
                    self.tsf.try_borrow().ok()?.as_ref()?.appended_preedit_at(snapshot.version, snapshot.paragraph)
                }).or_else(|| self.own_preedit(&snapshot?));
                let caret = snapshot.and_then(|snapshot| {
                    if composing && preedit.is_none() {
                        return None;
                    }
                    let byte = preedit.as_ref().map_or(snapshot.caret, |transient| transient.anchor);
                    let position = snapshot.text.get(..byte)?.encode_utf16().count();
                    Some(TextCaret {
                        position: i32::try_from(position).ok()?,
                        source: preview.displayed_caret_at(byte, !composing && preedit.is_none()).ok()?,
                    })
                }).or_else(|| cell_caret.map(|source| TextCaret { position: 0, source }));
                let anchor = if composing {
                    None
                } else {
                    snapshot.and_then(|snapshot| {
                        let byte = snapshot.anchor?;
                        let position = snapshot.text.get(..byte)?.encode_utf16().count();
                        Some(TextCaret {
                            position: i32::try_from(position).ok()?,
                            source: preview.active_caret_at(byte).ok()?,
                        })
                    })
                };
                let body_span = preview.body_span_fragments();
                let cell_span = preview.cell_span_fragments();
                let protected_notice = self.document_protection.get().label().map(|label| match preview.notice() {
                    Some(notice) => format!("{label} · {notice}"),
                    None => label.to_owned(),
                });
                // N014: a selected rotated one-line box shows its restored caret without input.
                let rotated_caret = (focused && !composing && !self.file_prompt.get())
                    .then(|| preview.rotated_text_box_caret()).flatten();
                let selected_text_box = (focused && !composing && !self.file_prompt.get())
                    .then(|| preview.visible_selected_text_box()).flatten()
                    .or_else(|| rotated_caret.map(|(owner, _)| owner))
                    .map(|owner| crate::render::SelectedTextBoxFrame {
                        owner,
                        version: preview.document_version(),
                        tab: self.active_document_tab(),
                    });
                let text_box_caret = self.rectangle_caret.get().filter(|scope| Some(*scope) == selected_text_box);
                let rotated_caret = rotated_caret.zip(selected_text_box).map(|((_, acp), scope)| (scope, acp));
                let group_frame = self.current_group_frame(hwnd, &preview);
                let mut group = self.group_text_highlight.borrow_mut();
                let reprojected = group.as_ref().and_then(|selection| {
                    let GroupTextHit::Direct(_) = &selection.hit else { return None };
                    let frame = group_frame.filter(|frame| *frame != selection.frame)?;
                    if self.model_session.has_request() || self.model_session.has_review() { return None; }
                    frame.keeps_direct_group_visible(selection.frame, &preview, selection.bounds()?)
                        .then_some((frame, selection.clone()))
                });
                if group.as_ref().is_some_and(|selection| {
                    (group_frame != Some(selection.frame) && reprojected.is_none())
                        || preview.group_text_hit(selection.point.0, selection.point.1).as_ref() != Some(&selection.hit)
                        || !preview.group_file_is_current()
                }) {
                    *group = None;
                    self.story_writes_suspended.set(self.rectangle_caret.get().is_some());
                }
                let group_bounds = group.as_ref().and_then(GroupTextHighlight::bounds);
                drop(group);
                let rectangle_set = preview.rectangle_set_highlights();
                let mut object_mix = preview.ordered_object_bounds();
                // A chosen OLE object is framed with Hangul's eight handles, as other chosen objects.
                object_mix.extend(preview.selected_ole_object().map(|ole| ole.bounds));
                object_mix.extend(preview.inner_object_bounds());
                let frame = Frame {
                    view: self.view.get(),
                    sheet: preview.sheet(),
                    document_page: preview.page(),
                    notice: if text_box_caret.is_some() {
                        Some("글상자 시작에 영문 또는 숫자 한 자 입력 · Esc로 종료")
                    } else {
                        protected_notice.as_deref().or_else(|| preview.notice())
                    },
                    focused,
                    caret: caret.filter(|_| group_bounds.is_none()),
                    anchor: anchor.filter(|_| group_bounds.is_none()),
                    preedit: preedit.as_ref().filter(|_| group_bounds.is_none()),
                    search: if preview.has_body_span() {
                        body_span.as_ref()
                    } else if cell_span.is_empty() {
                        preview.cell_search_fragments()
                    } else {
                        // A block across the paragraphs of a cell (12-16).
                        cell_span.as_slice()
                    },
                    // A chosen picture keeps its look: the handles around it mark it, as in Hangul.
                    cell_block: if let Some(bounds) = group_bounds.as_ref() { std::slice::from_ref(bounds) } else { cell_block },
                    selected_picture_pair: picture_pair,
                    selected_direct_objects: direct_objects,
                    selected_equation: preview.selected_equation().map(|equation| equation.owner),
                    selected_rectangle_pair: preview.rectangle_pair_highlights(),
                    selected_rectangle_triple: preview.rectangle_triple_highlights(),
                    selected_rectangle_set: &rectangle_set,
                    selected_object_bounds: &object_mix,
                    selected_rectangle: self.visible_selected_rectangle(hwnd, &preview).map(|rectangle| rectangle.owner),
                    selected_text_box,
                    text_box_caret: text_box_caret.map(|scope| (scope, self.rectangle_caret_acp.get())).or(rotated_caret),
                    text_box_caret_painted: Some(&self.rectangle_caret_painted),
                    painted_object_owners: Some(&painted_object_owners),
                };
                renderer.set_tiles(tiles);
                self.prepare_object_overlay(&preview);
                renderer.set_body_margins(self.chrome_body_margins(&preview));
                renderer.set_body_gutter(self.chrome_body_gutter(&preview));
                renderer.set_cell_edges(if self.chrome_attached() { preview.cell_edge_styles() } else { Vec::new() });
                crate::render::set_table_line_colors(preview.table_line_colors());
                crate::render::set_table_cell_lines(if self.chrome_attached() { preview.table_cell_lines() } else { Vec::new() });
                renderer.set_change_marks(if self.chrome_attached() { self.tracked_change_marks(hwnd, &preview) } else { Default::default() });
                renderer.set_control_marks(if self.chrome_attached() && crate::hangul_chrome::view_flag("조판 부호") {
                    preview.control_mark_positions()
                } else {
                    Vec::new()
                });
                renderer.set_memos(if self.chrome_attached() {
                    preview.annotation_marks(crate::hangul_chrome::view_flag("메모"), crate::hangul_chrome::view_flag("메모 안내선"))
                } else {
                    Default::default()
                });
                renderer.set_story_backdrop(preview.story_backdrop());
                renderer.set_quick_marks(self.quick_bookmark_marks(&preview));
                renderer.set_field_guides(if self.chrome_attached() { preview.field_guide_marks() } else { Vec::new() });
                renderer.set_form_marks(preview.form_marks());
                renderer.set_paragraph_marks(if self.chrome_attached() && crate::hangul_chrome::view_flag("문단 부호") {
                    preview.paragraph_end_marks()
                } else {
                    Vec::new()
                });
                match renderer.draw_in_viewport(hwnd, surface, dpi, &frame, self.tab_height.get(), self.document_client_left(hwnd), size.width) {
                    Ok(carets) => {
                        self.group_paint_frame.set(group_frame);
                        if let Some((frame, old)) = reprojected {
                            let current = self.current_group_frame(hwnd, &preview) == Some(frame)
                                && !self.model_session.has_request() && !self.model_session.has_review()
                                && preview.group_file_is_current();
                            let mut group = self.group_text_highlight.borrow_mut();
                            if let Some(selected) = group.as_mut().filter(|selected| {
                                selected.frame == old.frame && selected.point == old.point && selected.hit == old.hit
                                    && selected.root_selected == old.root_selected
                            }) {
                                if current {
                                    selected.frame = frame;
                                } else {
                                    *group = None;
                                    self.story_writes_suspended.set(self.rectangle_caret.get().is_some());
                                    invalidate(hwnd);
                                }
                            }
                        }
                        preview.record_painted_object_owners(Some(painted_object_owners.into_inner()));
                        let restored_mixed = restore_scope.is_some_and(|before| {
                            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                            if let Some(hook) = BEFORE_MIXED_RESTORE_PUBLICATION.with_borrow_mut(Option::take) { hook(); }
                            // The page may have painted while an external process
                            // replaced its file or switched the active workspace.
                            if self.mixed_restore_frame_scope(&preview).as_ref() != Some(&before) {
                                preview.clear_mixed_object_focus();
                                return false;
                            }
                            if pending_direct {
                                preview.publish_direct_object_triple((before.0, before.1, before.2.generation))
                            } else {
                                preview.publish_painted_mixed_object_restore()
                            }
                        });
                        if direct_highlight && self.mixed_restore_frame_scope(&preview) != direct_scope {
                            preview.clear_mixed_object_focus();
                            invalidate(hwnd);
                        }
                        if restored_mixed || !preview.retain_painted_mixed_objects() { invalidate(hwnd); }
                        let restored_group = !pending_mixed && !pending_direct && !cell_view
                            && self.group_text_highlight.borrow().is_none()
                            && group_frame.and_then(|frame| {
                                if self.current_group_frame(hwnd, &preview) != Some(frame) { return None; }
                                self.restore_direct_group_focus_after_paint(&preview, frame)
                            }).is_some_and(|selection| {
                                *self.group_text_highlight.borrow_mut() = Some(selection);
                                self.story_writes_suspended.set(true);
                                invalidate(hwnd);
                                true
                            });
                        self.first_frame.set(true);
                        self.paint_error.set(None);
                        if self.rectangle_caret.get().is_some() || cell_view || picture.is_some()
                            || picture_pair.is_some() || direct_highlight || restored_mixed || restored_group
                            || group_bounds.is_some() {
                            self.clear_tsf_viewport();
                        } else {
                            self.publish_tsf_viewport(hwnd, size, dpi, carets);
                        }
                        self.publish_accessible_page(preview.page_with_version());
                    }
                    Err(error) => {
                        self.clear_group_text_highlight();
                        preview.clear_mixed_object_focus();
                        self.paint_error.set(Some(error.code()));
                        self.clear_tsf_viewport();
                        self.publish_accessible_page(None);
                    }
                }
            }
        } else {
            self.clear_tsf_viewport();
            self.publish_accessible_page(None);
        }
        let _ = unsafe { EndPaint(hwnd, &paint) };
        self.recheck_ordered_restore_after_paint(hwnd);
        self.place_box_editor(hwnd);
        self.follow_note_growth(hwnd);
        self.refresh_chrome();
    }

    pub(super) fn publish_accessible_page(&self, page: Option<(DocumentVersion, &DocumentPage)>) {
        let version = page.map(|(version, page)| (version, page.index));
        if self.accessible_version.get() == version {
            return;
        }
        let Ok(provider) = self.accessibility.try_borrow() else { return };
        if let Some(provider) = provider.as_ref() {
            if provider.publish(page.map(|(_, page)| page)).is_ok() {
                self.accessible_version.set(version);
            }
        }
    }

    pub(super) fn clear_tsf_viewport(&self) {
        if let Ok(tsf) = self.tsf.try_borrow() {
            if let Some(tsf) = tsf.as_ref() {
                let _ = tsf.clear_geometry();
            }
        }
    }
}
