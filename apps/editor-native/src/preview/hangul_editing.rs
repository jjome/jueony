//! 한글 단축키로 여는 본문 편집 (N021 2차): 단 나누기, 보통 모양, 빠른 내어쓰기, 커서 위치 이력의 캐럿 이동.

use super::*;

/// 문단 거리 단위(1/14400 인치)와 DIP(1/96 인치)의 비.
const UNITS_PER_DIP: f64 = 150.0;
const MEASURE_LIMIT: i32 = 999 * 200;
/// 그림 크기의 아래·위 한계(1mm·1m, HWP 단위).
const PICTURE_NUDGE_MIN: u32 = 283;
const PICTURE_NUDGE_MAX: u32 = 283_465;

/// 첫 줄 글자 폭(DIP)을 문단 거리 단위로. 1~`MEASURE_LIMIT`만 받는다.
fn hanging_indent_units(width: f64) -> Option<i32> {
    let units = (width * UNITS_PER_DIP).round();
    (units >= 1.0 && units <= f64::from(MEASURE_LIMIT)).then_some(units as i32)
}

impl Preview {
    pub(crate) fn can_insert_column_break(&self) -> bool {
        self.page_break_position().is_ok_and(|(version, at)| self.editor.can_insert_column_break(version, at))
    }

    /// 캐럿 뒤를 다음 단으로 보낸다(Ctrl+Shift+Enter). 한글처럼 한 단 구역에서는 다음 쪽의 단이다.
    pub(crate) fn insert_column_break(&mut self) -> bool {
        let Ok((version, at)) = self.page_break_position() else {
            self.show_notice("단을 나눌 본문 위치에 캐럿을 놓으세요.");
            return false;
        };
        if !self.editor.can_insert_column_break(version, at) {
            self.show_notice("개체나 필드가 없는 본문 문단에 캐럿을 놓고 단을 나누세요.");
            return false;
        }
        let result = self.editor.insert_column_break(version, at);
        let changed = result.is_ok();
        if changed {
            self.cancel_pending_input();
        }
        self.apply_edit(result);
        changed
    }

    /// 다단 설정 나누기(메뉴 창)와 단 설정 나누기(Ctrl+Alt+Enter)의 대상 캐럿과 그 자리 단 영역의 단 수·간격.
    /// 같은 너비 단이 아닌 영역은 단 수를 읽을 수 없어 한 단으로 제안한다.
    pub(crate) fn multi_column_break_target(
        &self,
    ) -> Result<((DocumentVersion, TextPosition), (u8, PageLength)), DocumentError> {
        let (version, at) = self.page_break_position()?;
        if !self.editor.can_insert_multi_column_break(version, at) {
            return Err(DocumentError::Unsupported);
        }
        let columns = self.editor.region_columns_at(version, at.paragraph).unwrap_or((1, PageLength(0)));
        Ok(((version, at), columns))
    }

    pub(crate) fn can_insert_multi_column_break(&self) -> bool {
        self.multi_column_break_target().is_ok()
    }

    /// 단 설정 나누기(Ctrl+Alt+Enter): 한글처럼 묻지 않고, 캐럿 자리 단 영역의 단 수·간격
    /// 그대로 캐럿 뒤에 새 단 영역을 연다. 같은 너비 단이 아닌 영역은 단 정의를 그대로 옮길 수
    /// 없어 다단 설정 나누기 창으로 보낸다.
    pub(crate) fn insert_column_settings_break(&mut self) -> bool {
        let target = self.page_break_position().ok()
            .filter(|(version, at)| self.editor.can_insert_multi_column_break(*version, *at));
        let Some((version, at)) = target else {
            self.show_notice("개체나 필드가 없는 본문 문단에 캐럿을 놓고 단 설정을 나누세요.");
            return false;
        };
        let Ok((count, gap)) = self.editor.region_columns_at(version, at.paragraph) else {
            self.show_notice("너비가 다른 단 영역은 다단 설정 나누기 창에서 단 수와 간격을 정하세요.");
            return false;
        };
        self.insert_captured_multi_column_break((version, at), count, gap)
    }

    /// 단 수를 묻는 동안 캐럿·문서가 그대로였을 때만 캐럿 뒤를 새 단 영역으로 나눈다.
    pub(crate) fn insert_captured_multi_column_break(
        &mut self, target: (DocumentVersion, TextPosition), count: u8, gap: PageLength,
    ) -> bool {
        if self.page_break_position().ok() != Some(target) {
            self.show_notice("단 수를 고르는 동안 캐럿이나 문서가 바뀌어 다단 설정을 나누지 않았습니다.");
            return false;
        }
        match self.editor.insert_multi_column_break(target.0, target.1, count, gap) {
            Ok(receipt) => {
                self.cancel_pending_input();
                self.apply_edit(Ok(receipt));
                true
            }
            Err(DocumentError::InvalidRange) => {
                self.show_notice("단 수와 간격이 본문 폭에 맞지 않습니다.");
                false
            }
            Err(error) => {
                self.apply_edit(Err(error));
                false
            }
        }
    }

    /// 보통 모양(Alt+Shift+C): 블록의 글자 속성을 모두 끄고, 블록이 없으면 다음에 칠 글자에 적용한다.
    pub(crate) fn set_plain_selected_character_shape(&mut self) {
        self.make_characters_plain();
    }

    pub(crate) fn can_quick_hanging_indent(&self) -> bool {
        self.quick_hanging_indent_offset().is_some() || self.story_hanging_indent().is_some()
    }

    /// The caret's paragraph and the width up to the caret, when it is in a cell (merged and nested
    /// ones too) or a text box.
    fn story_hanging_indent(&self) -> Option<(jueony_editor_native::text_format::FormatTarget, i32)> {
        use jueony_editor_native::text_format::FormatTarget;
        use jueony_editor_native::{CellConversionSpan, CellTextRange, CommentParagraph, ConversionPlace, StoryParagraph};
        if self.pending_high_surrogate.is_some() || self.block_selection_active()
            || self.active_cell_view().is_some_and(|view| view.text_anchor.is_some())
        {
            return None;
        }
        let (place, byte) = self.hidden_comment_place()?.ok()?;
        if byte == 0 {
            return None;
        }
        let start = self.editor.place_caret_rect(self.version, &place, 0)?;
        let caret = self.editor.place_caret_rect(self.version, &place, byte)?;
        let width = if start.turned { caret.y - start.y } else { caret.x - start.x };
        let offset = hanging_indent_units(width)?;
        let bytes = byte..byte;
        let target = match place {
            CommentParagraph::Story(StoryParagraph::Cell(paragraph)) => FormatTarget::Cell(CellConversionSpan::Text(CellTextRange { paragraph, bytes })),
            CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph }) => FormatTarget::Places(vec![(
                ConversionPlace::Story { anchor: owner.anchor, path: vec![(owner.control, 0, paragraph)] }, bytes,
            )]),
            CommentParagraph::NestedCell(address) => FormatTarget::Cell(CellConversionSpan::NestedText { address, bytes }),
            _ => return None,
        };
        Some((target, offset))
    }

    /// 첫 줄의 캐럿 위치를 기준으로 둘째 줄부터 내어 쓴다(Shift+Tab).
    pub(crate) fn quick_hanging_indent(&mut self) {
        let story = self.story_hanging_indent();
        let Some(offset) = story.as_ref().map(|(_, offset)| *offset).or_else(|| self.quick_hanging_indent_offset()) else {
            return self.show_notice("둘째 줄부터 맞출 위치에 캐럿을 놓으세요.");
        };
        let look = match &story {
            Some((target, _)) => self.look_at(target),
            None => self.format_look(),
        };
        let Ok(before) = look.map(|look| look.geometry) else {
            return self.show_notice("현재 문단의 내어쓰기를 바꿀 수 없습니다.");
        };
        // 첫 줄 시작은 그대로 두고 나머지 줄을 캐럿 위치로 옮긴다.
        let first_line = before.margin_left.saturating_add(before.indent.max(0));
        if !(0..=MEASURE_LIMIT).contains(&first_line) || !(1..=MEASURE_LIMIT).contains(&offset) {
            return self.show_notice("현재 문단의 내어쓰기를 바꿀 수 없습니다.");
        }
        let after = jueony_editor_native::ParagraphGeometry { margin_left: first_line, indent: -offset, ..before };
        if after == before {
            return self.show_notice("현재 문단은 이미 그 위치에서 내어 쓰고 있습니다.");
        }
        if let Some((target, _)) = story {
            let change = jueony_editor_native::text_format::ParagraphChange { geometry: Some((before, after)), ..Default::default() };
            if self.apply_format(&jueony_editor_native::text_format::FormatRequest::paragraphs(target, change)).is_err() {
                self.show_notice("현재 문단의 내어쓰기를 바꿀 수 없습니다.");
            }
            return;
        }
        // The paragraph's lines and the paragraphs after it are laid out again at once.
        self.change_paragraphs(jueony_editor_native::text_format::ParagraphChange {
            geometry: Some((before, after)), ..Default::default()
        });
    }

    /// 첫 줄의 시작과 캐럿 사이 거리(문단 거리 단위). 첫 줄이 아니거나 선택이 있으면 `None`.
    fn quick_hanging_indent_offset(&self) -> Option<i32> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.block_selection_active()
            || self.has_body_span() || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.merged_cell.is_some()
            || self.pending_high_surrogate.is_some() || !matches!(self.selected_bytes(), Ok(None))
            || self.caret.byte == 0
        {
            return None;
        }
        let start = self.editor.caret_rect(self.version, TextPosition { byte: 0, ..self.caret }).ok()?;
        let caret = self.editor.caret_rect(self.version, self.caret).ok()?;
        if caret.x <= start.x {
            return None;
        }
        if start.page_index != caret.page_index || (start.y - caret.y).abs() > 0.5 {
            // From a later line the second line on moves to the caret too.
            return hanging_indent_units(caret.x - start.x);
        }
        // Caret rectangles round x to 0.1 DIP (15 units here); the layout's own glyph positions
        // give the width Hangul stores (12-13: "가나다 " -6832, the rounded carets -6825).
        let width = self.editor.first_line_advance(self.version, caret.page_index, self.caret)
            .filter(|width| (width - (caret.x - start.x)).abs() <= 0.1)
            .unwrap_or(caret.x - start.x);
        hanging_indent_units(width)
    }

    /// 커서 위치 이력의 본문·표 셀 위치로 캐럿을 옮긴다. 옮긴 캐럿의 화면 위치를 돌려준다.
    /// 문서가 바뀌어 없는 자리면 `None`이다.
    pub(crate) fn move_caret_to_story(&mut self, target: jueony_editor_native::StoryPosition) -> Option<BodyCaretRect> {
        if self.cell_view_active() || self.has_read_only_body_span()
            || self.has_read_only_direct_objects() || self.pending_high_surrogate.is_some()
        {
            return None;
        }
        let destination = match target.paragraph {
            DocumentSourceLocation::Body(paragraph) => {
                let target = TextPosition { paragraph, byte: target.byte };
                let text = self.editor.paragraph(self.version, paragraph).ok()?;
                if !text.is_char_boundary(target.byte) {
                    return None;
                }
                let destination = self.editor.caret_rect(self.version, target).ok()?;
                self.set_body_selection(target, target, true)?;
                destination
            }
            DocumentSourceLocation::Cell(paragraph) => {
                let target = CellTextPosition { paragraph, byte: target.byte };
                let text = self.editor.cell_paragraph(self.version, paragraph).ok()?;
                if !text.is_char_boundary(target.byte) {
                    return None;
                }
                self.focus_direct_cell_caret(target).ok()?
            }
        };
        self.block_selection = None;
        self.clear_wrapped_line_end();
        Some(destination)
    }

    /// 쉬운 책갈피 표시: 보이는 쪽에서 기억한 문단(본문·표 셀)이 시작하는 자리(x, y, 높이, 쪽 DIP)와
    /// 그 칸의 숫자. 문서에 없는 문단은 뺀다.
    pub(crate) fn quick_mark_rects(&self, places: &[(DocumentSourceLocation, char)]) -> Vec<([f32; 3], char)> {
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        places.iter().filter_map(|&(place, digit)| {
            let rect = match place {
                DocumentSourceLocation::Body(paragraph) => self.editor.caret_rect(self.version, TextPosition { paragraph, byte: 0 }).ok()?,
                DocumentSourceLocation::Cell(paragraph) => {
                    self.editor.cell_caret_rect(self.version, CellTextPosition { paragraph, byte: 0 }).ok()?
                }
            };
            (rect.page_index == shown).then(|| ([rect.x as f32, rect.y as f32, rect.height as f32], digit))
        }).collect()
    }

    /// 판 `since` 뒤의 본문·셀 글자 변경(커서 위치 이력이 기록한 자리를 옮길 때 쓴다).
    pub(crate) fn text_changes_since(&self, since: DocumentVersion) -> Vec<jueony_editor_native::TextChange> {
        self.editor.text_changes_since(since)
    }

    pub(crate) fn can_nudge_selected_picture(&self) -> bool {
        self.picture_resize_for_edit().is_ok()
    }

    /// 선택한 글자처럼 놓인 PNG의 너비(`dx`)·높이(`dy`)를 HWP 단위만큼 바꾼다(Shift+화살표).
    pub(crate) fn nudge_selected_picture(&mut self, dx: i32, dy: i32) -> Result<bool, DocumentError> {
        let capture = self.picture_resize_for_edit()?;
        let resize = |length: PageLength, delta: i32| -> Result<PageLength, DocumentError> {
            let next = i64::from(length.0) + i64::from(delta);
            if !(i64::from(PICTURE_NUDGE_MIN)..=i64::from(PICTURE_NUDGE_MAX)).contains(&next) {
                return Err(DocumentError::Unsupported);
            }
            Ok(PageLength(next as u32))
        };
        let (width, height) = capture.size;
        let size = (resize(width, dx)?, resize(height, dy)?);
        self.apply_picture_resize(capture, size)
    }

    /// 고른 떠 있는 PNG. 글자처럼 놓인 그림·다른 쪽의 선택은 `None`.
    fn selected_floating_picture(&self) -> Option<BodyObjectAddress> {
        let (_, _, owner) = self.picture_focus?;
        if self.selected_caption_owner() != Some(owner) {
            return None;
        }
        self.editor.floating_png_placement(self.version, owner).ok().map(|_| owner)
    }

    /// 현재 개정에서 떠 있는 PNG 하나의 위치·순서·글 앞뒤 배치.
    pub(crate) fn floating_png_placement(
        &self, owner: BodyObjectAddress,
    ) -> Result<jueony_editor_native::floating_picture_editing::FloatingPicturePlacement, DocumentError> {
        self.editor.floating_png_placement(self.version, owner)
    }

    pub(crate) fn can_edit_selected_floating_picture(&self) -> bool {
        self.selected_floating_picture().is_some()
    }

    /// 고른 떠 있는 PNG를 옮기거나 순서·글 앞뒤 배치를 바꾼다(한글 개체 키). 선택은 유지한다.
    pub(crate) fn edit_selected_floating_picture(
        &mut self, edit: jueony_editor_native::floating_picture_editing::FloatingPictureEdit,
    ) -> Result<bool, DocumentError> {
        let owner = self.selected_floating_picture().ok_or(DocumentError::Unsupported)?;
        let updated = self.editor.edit_floating_png(self.version, owner, edit)?;
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_story_page(updated);
        self.picture_focus = self.page()
            .filter(|page| page.pictures.iter().any(|picture| picture.owner == Some(owner)))
            .map(|page| (updated, page.index, owner));
        Ok(true)
    }

    /// 커서 위치 이력이 기록할 현재 캐럿(본문 또는 표 셀)과 블록이 있는지. 셀 보기·개체·읽기
    /// 선택에서는 `None`.
    pub(crate) fn caret_history_mark(&self) -> Option<(DocumentVersion, jueony_editor_native::StoryPosition, bool)> {
        if self.cell_view_active() || self.has_read_only_body_span() || self.has_read_only_direct_objects() {
            return None;
        }
        if let Some(cell) = self.cell_focus {
            let position = jueony_editor_native::StoryPosition {
                paragraph: DocumentSourceLocation::Cell(cell.caret.paragraph), byte: cell.caret.byte,
            };
            return Some((self.version, position, cell.anchor.is_some_and(|anchor| anchor != cell.caret.byte)));
        }
        let position = jueony_editor_native::StoryPosition {
            paragraph: DocumentSourceLocation::Body(self.caret.paragraph), byte: self.caret.byte,
        };
        Some((self.version, position, self.selection.anchor().is_some_and(|anchor| anchor != self.caret)))
    }
}

#[cfg(test)]
mod tests {
    use super::{MEASURE_LIMIT, UNITS_PER_DIP};

    #[test]
    fn n021_hanging_indent_units_follow_paragraph_distance_scale() {
        // 1pt는 200단위, 1DIP는 0.75pt이다.
        assert_eq!(UNITS_PER_DIP, 200.0 * 0.75);
        assert_eq!(MEASURE_LIMIT, 199_800);
    }

    #[test]
    fn n021_quick_hanging_indent_stores_the_width_hangul_stores() {
        // 한글 2024(12-13): 기본 함초롬바탕 10pt 문단의 "가나다 " 뒤에서 Shift+Tab을 누르면 첫 줄 -6832
        // (972 × 3 + 500 HWPUNIT). 0.1 DIP로 반올림한 캐럿 좌표로 재면 -6825였다.
        let mut preview = super::Preview::new().unwrap();
        for unit in "가나다 라마바".encode_utf16() {
            preview.committed_unit(unit);
        }
        let paragraph = preview.caret.paragraph;
        let at = jueony_editor_native::StoryPosition {
            paragraph: jueony_editor_native::DocumentSourceLocation::Body(paragraph), byte: "가나다 ".len(),
        };
        assert!(preview.move_caret_to_story(at).is_some());
        assert_eq!(preview.quick_hanging_indent_offset(), Some(6832));
        preview.quick_hanging_indent();
        let geometry = preview.editor.paragraph_geometry(preview.version, paragraph).unwrap();
        assert_eq!(geometry.indent, -6832);
    }

    #[test]
    fn n021_caret_history_moves_between_body_and_cells() {
        let mut preview = super::Preview::new().unwrap();
        for unit in "가나다".encode_utf16() {
            preview.committed_unit(unit);
        }
        let paragraph = preview.caret.paragraph;
        let body = jueony_editor_native::StoryPosition {
            paragraph: jueony_editor_native::DocumentSourceLocation::Body(paragraph), byte: 3,
        };
        assert!(preview.move_caret_to_story(body).is_some());
        let (_, position, block) = preview.caret_history_mark().unwrap();
        assert_eq!((position, block), (body, false));
        // 없는 자리(글자 가운데, 없는 문단)로는 옮기지 않는다.
        assert!(preview.move_caret_to_story(jueony_editor_native::StoryPosition { byte: 1, ..body }).is_none());
        let missing = jueony_editor_native::Paragraph { index: 9, ..paragraph };
        let missing = jueony_editor_native::StoryPosition {
            paragraph: jueony_editor_native::DocumentSourceLocation::Body(missing), byte: 0,
        };
        assert!(preview.move_caret_to_story(missing).is_none());
        assert_eq!(preview.caret_history_mark().unwrap().1, body);
    }
}
