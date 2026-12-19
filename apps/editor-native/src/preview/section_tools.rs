//! 쪽 메뉴: commands on the caret's section from anywhere in it (줄 번호, 단 목록, 쪽 여백 목록),
//! joining sections at a break, moving between columns, 문서 끼워 넣기 and 쪽 번호 넣기.
use super::*;
use jueony_editor_native::{DocumentInsertOptions, PageMargins, PageNumberText, SectionLineNumbers};

/// 쪽 여백 목록.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarginPreset { Basic, Narrow, Normal, Wide }

impl MarginPreset {
    /// 왼쪽, 오른쪽, 위쪽, 아래쪽, 머리말, 꼬리말 in mm.
    fn millimetres(self) -> [f64; 6] {
        match self {
            // The margins a new document has in Hangul.
            Self::Basic => [30.0, 30.0, 20.0, 15.0, 15.0, 15.0],
            Self::Narrow => [10.0, 10.0, 10.0, 10.0, 5.0, 5.0],
            Self::Normal => [20.0, 20.0, 15.0, 15.0, 10.0, 10.0],
            Self::Wide => [40.0, 40.0, 25.0, 25.0, 15.0, 15.0],
        }
    }

    fn margins(self, gutter: PageLength) -> PageMargins {
        let [left, right, top, bottom, header, footer] = self.millimetres()
            .map(|value| PageLength((value * 7200.0 / 25.4).round() as u32));
        PageMargins { left, right, top, bottom, header, footer, gutter }
    }
}

impl Preview {
    /// The version and a place in the caret's section. The caret may also stand in a table cell:
    /// the section's settings do not depend on where in it the caret is.
    pub(crate) fn section_target(&self) -> Result<(DocumentVersion, TextPosition), DocumentError> {
        if let Ok(target) = self.body_insertion() {
            return Ok(target);
        }
        if self.has_read_only_body_span() || self.has_read_only_direct_objects() {
            return Err(DocumentError::InvalidRange);
        }
        let paragraph = match self.cell_focus {
            Some(cell) => cell.caret.paragraph.table.anchor,
            None => self.caret.paragraph,
        };
        Ok((self.version, TextPosition { paragraph, byte: 0 }))
    }

    /// Shows the document after an edit of the whole section, wherever the caret is.
    pub(super) fn refresh_section_edit(&mut self, updated: DocumentVersion) {
        if self.cell_focus.is_some() {
            self.publish_page_setup(updated);
        } else {
            self.refresh_formatted_body(updated);
        }
    }

    /// Which 쪽 여백 목록 entry the caret's section has now.
    pub(crate) fn margin_preset(&self) -> Option<MarginPreset> {
        let (_, _, setup) = self.current_page_setup().ok()?;
        let near = |a: PageLength, b: PageLength| a.0.abs_diff(b.0) <= 6;
        [MarginPreset::Basic, MarginPreset::Narrow, MarginPreset::Normal, MarginPreset::Wide].into_iter().find(|preset| {
            let (have, want) = (setup.margins, preset.margins(setup.margins.gutter));
            near(have.left, want.left) && near(have.right, want.right) && near(have.top, want.top)
                && near(have.bottom, want.bottom) && near(have.header, want.header) && near(have.footer, want.footer)
        })
    }

    pub(crate) fn apply_margin_preset(&mut self, preset: MarginPreset) -> Result<bool, DocumentError> {
        let (version, section, mut setup) = self.current_page_setup()?;
        setup.margins = preset.margins(setup.margins.gutter);
        self.apply_page_setup(version, section, setup)
    }

    /// 단 목록's 왼쪽 and 오른쪽: two columns, the narrow one on that side.
    pub(crate) fn apply_uneven_columns(&mut self, narrow_left: bool) -> Result<(), DocumentError> {
        let (version, at) = self.section_target()?;
        const GAP: u32 = 2268;
        let section = at.paragraph.section;
        let updated = self.editor.set_section_columns(version, section, 2, PageLength(GAP))?;
        self.refresh_section_edit(updated);
        let widths = self.editor.section_column_widths(updated, section)?;
        let room: u32 = widths.iter().map(|(width, _)| *width).sum();
        let first = if narrow_left { room / 3 } else { room - room / 3 };
        let updated = self.editor.set_section_column_widths(updated, section, &[(first, GAP), (room - first, 0)])?;
        self.refresh_section_edit(updated);
        Ok(())
    }

    /// 줄 번호 표시: on with Hangul's values the first time, then off and on with the section's own.
    pub(crate) fn toggle_line_numbers(&mut self) -> Result<bool, DocumentError> {
        let (version, section, mut settings) = self.current_section_line_numbers()?;
        settings.enabled = !settings.enabled;
        if settings.enabled && settings.distance == 0 {
            // 5 mm from the text.
            let (_, _, setup) = self.current_page_setup()?;
            settings.distance = u16::try_from(1417.min(setup.margins.left.0 / 2)).unwrap_or(0);
        }
        let updated = self.editor.set_section_line_numbers(version, section, settings)?;
        self.refresh_section_edit(updated);
        Ok(settings.enabled)
    }

    pub(crate) fn line_numbers_shown(&self) -> Option<SectionLineNumbers> {
        self.current_section_line_numbers().ok().map(|(_, _, settings)| settings)
    }

    /// The caret's paragraph, or every paragraph the block covers when it stays in one section.
    fn line_number_paragraphs(&self) -> Result<(DocumentVersion, usize, std::ops::RangeInclusive<usize>), DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return Err(DocumentError::InvalidRange);
        }
        let (start, end) = self.section_scope_selection().unwrap_or((self.caret, self.caret));
        let (first, last) = if body_order(start) <= body_order(end) { (start, end) } else { (end, start) };
        if first.paragraph.section != last.paragraph.section {
            return Err(DocumentError::InvalidRange);
        }
        Ok((self.version, first.paragraph.section, first.paragraph.index..=last.paragraph.index))
    }

    /// Whether 현재 문단 건너뜀 is on at the caret.
    pub(crate) fn paragraph_skips_line_numbers(&self) -> bool {
        self.line_number_paragraphs().is_ok_and(|(version, section, range)| {
            self.editor.paragraph_skips_line_numbers(version, Paragraph { section, index: *range.start() }).unwrap_or(false)
        })
    }

    /// 현재 문단 건너뜀: turns it over for the caret's paragraph or the block's paragraphs.
    pub(crate) fn toggle_paragraph_line_numbers(&mut self) -> Result<bool, DocumentError> {
        let skip = !self.paragraph_skips_line_numbers();
        let (version, section, range) = self.line_number_paragraphs()?;
        let updated = self.editor.set_paragraphs_skip_line_numbers(version, section, range, skip)?;
        self.refresh_formatted_body(updated);
        Ok(skip)
    }

    /// The left edge and width of each column on the shown page, in the page's own units.
    fn column_bands(&self) -> Option<Vec<(f64, f64)>> {
        let page = self.page()?;
        let (version, at) = self.body_insertion().ok()?;
        let section = at.paragraph.section;
        let setup = self.editor.section_page_setup(version, section).ok()?;
        let widths = self.editor.section_column_widths(version, section).ok()?;
        let paper = match setup.orientation {
            jueony_editor_native::PageOrientation::Portrait => setup.paper_width.0,
            jueony_editor_native::PageOrientation::Landscape => setup.paper_height.0,
        };
        if widths.len() < 2 || paper == 0 {
            return None;
        }
        let scale = page.size.width / f64::from(paper);
        let mut left = f64::from(setup.margins.left.0 + setup.margins.gutter.0);
        Some(widths.into_iter().map(|(width, gap)| {
            let band = (left * scale, f64::from(width) * scale);
            left += f64::from(width) + f64::from(gap);
            band
        }).collect())
    }

    /// 왼쪽 단으로 이동 and 오른쪽 단으로 이동: the caret goes to the same height in the column beside
    /// it, or to the line nearest to it there. `None` when there is no such column or text.
    pub(crate) fn move_to_adjacent_column(&mut self, right: bool) -> Option<BodyCaretRect> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_read_only_body_span()
            || self.has_read_only_direct_objects() || self.pending_high_surrogate.is_some()
        {
            return None;
        }
        let bands = self.column_bands()?;
        let caret = self.editor.caret_rect(self.version, self.caret).ok()?;
        let current = bands.iter().rposition(|(left, _)| *left <= caret.x + 1.0).unwrap_or(0);
        let wanted = if right { current + 1 } else { current.checked_sub(1)? };
        let (left, width) = *bands.get(wanted)?;
        let from = bands[current].0;
        let middle = caret.y + caret.height / 2.0;
        let x = (left + (caret.x - from).max(0.0)).min(left + width - 1.0);
        let page = self.page()?;
        // The lines of that column, nearest first; the caret goes in at the same place across.
        let mut lines: Vec<(f64, f64)> = page.text.iter()
            .filter(|run| !run.text.is_empty() && run.bounds.x + run.bounds.width > left && run.bounds.x < left + width)
            .map(|run| {
                let y = run.bounds.y + run.bounds.height / 2.0;
                (y, x.clamp(run.bounds.x, (run.bounds.x + run.bounds.width - 0.01).max(run.bounds.x)))
            }).collect();
        lines.sort_by(|a, b| (a.0 - middle).abs().total_cmp(&(b.0 - middle).abs()).then((a.1 - x).abs().total_cmp(&(b.1 - x).abs())));
        let page_index = page.index;
        let target = std::iter::once((middle, x)).chain(lines).find_map(|(y, x)| {
            let at = self.body_hit(x, y)?;
            let rect = self.editor.caret_rect(self.version, at).ok()?;
            (rect.page_index == page_index && rect.x >= left - 2.0 && rect.x <= left + width + 2.0).then_some(at)
        })?;
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        self.set_body_selection(target, target, true)?;
        Some(destination)
    }

    /// Backspace at the very start of a section: it joins the section before, as in Hangul.
    pub(super) fn join_section_backward(&mut self) -> bool {
        let section = self.caret.paragraph.section;
        if section == 0 || self.caret.paragraph.index != 0 {
            return false;
        }
        match self.editor.merge_section_boundary(self.version, section) {
            Ok(receipt) => self.apply_edit(Ok(receipt)),
            Err(_) => self.show_notice("이 구역은 앞 구역과 합칠 수 없습니다."),
        }
        true
    }

    /// Delete at a body paragraph's end: the next paragraph joins it, and at the end of a
    /// section the next section does, taking this one's settings.
    pub(super) fn join_body_forward(&mut self) {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return;
        }
        let paragraph = self.caret.paragraph;
        let next = Paragraph { index: paragraph.index + 1, ..paragraph };
        let result = if self.editor.paragraph(self.version, next).is_ok() {
            self.editor.join_paragraphs(self.version, paragraph)
        } else if self.editor.paragraph(self.version, Paragraph { section: paragraph.section + 1, index: 0 }).is_ok() {
            self.editor.merge_section_boundary(self.version, paragraph.section + 1)
        } else {
            return;
        };
        self.apply_edit(result);
    }

    /// 문서 끼워 넣기 with the choices of Hangul's dialog.
    pub(crate) fn insert_document_with(&mut self, bytes: &[u8], options: &DocumentInsertOptions) -> Result<(), DocumentError> {
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_document_with(self.version, self.caret, bytes, options)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// 쪽 번호 넣기 at the caret, in number shape `format`.
    pub(crate) fn insert_page_number_text(&mut self, what: PageNumberText, format: u8) -> Result<(), DocumentError> {
        // In a table cell, a nested cell or a chosen text box the number goes to the caret there.
        if let Some(place) = self.hidden_comment_place() {
            let (place, byte) = place?;
            let (version, byte) = self.editor.insert_page_number_in(self.version, &place, byte, what, format)?;
            self.cancel_pending_input();
            self.return_to_hidden_comment(&jueony_editor_native::HiddenCommentAddress { paragraph: place, control: 0, byte }, version);
            return Ok(());
        }
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_page_number_text(self.version, self.caret, what, format)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }
}
