//! 표/셀 속성 for a whole table (P, L and C on a chosen table): the settings Jueony can read and
//! change, gathered for one dialog and applied together.

use super::*;
use jueony_editor_native::{BodyObjectAddress, BodyObjectStory, TableAddress, TablePagination};

/// What 표/셀 속성 shows and changes for one body table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TableProperties {
    /// 바깥 여백: left, right, top, bottom in HWP units; `None` when Jueony cannot change it here.
    pub(crate) outer: Option<[i16; 4]>,
    /// 모든 셀의 안 여백: left, right, top, bottom in HWP units; `None` when Jueony cannot change it here.
    pub(crate) padding: Option<[i16; 4]>,
    /// 쪽 경계에서 나누는 방식과 제목 줄 자동 반복.
    pub(crate) pagination: Option<TablePagination>,
    /// Whether the table has a caption.
    pub(crate) caption: bool,
    /// The fill of every cell when they share one; `None` for no fill or mixed fills.
    pub(crate) fill: Option<[u8; 3]>,
    /// 무늬 over that fill: (모양 1 가로줄 … 6 격자, 무늬 색).
    pub(crate) pattern: Option<(u8, [u8; 3])>,
    /// 그러데이션 shared by every cell, read instead of a fill colour.
    pub(crate) gradient: Option<jueony_editor_native::TableGradient>,
    /// 그림's 채우기 유형 when every cell shows one picture; a new picture goes separately.
    pub(crate) picture: Option<u8>,
    /// 번호 종류 (0 없음, 1 그림, 2 표, 3 수식); `None` when Jueony cannot change it here.
    pub(crate) numbering: Option<u8>,
    /// 글자처럼 취급 and 본문과의 배치 (0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로); `None` when
    /// Jueony cannot change them here.
    pub(crate) placement: Option<(bool, u8)>,
    /// 셀 간격 in HWP units; `None` when Jueony cannot change it here.
    pub(crate) cell_spacing: Option<i16>,
    /// 너비 and 높이 of the whole table; `None` when Jueony cannot change them here.
    pub(crate) size: Option<(jueony_editor_native::PageLength, jueony_editor_native::PageLength)>,
    /// 크기 고정 and 개체 보호하기; `None` when Jueony cannot change them here.
    pub(crate) protection: Option<(bool, bool)>,
    /// 가로·세로 위치 of a floating table; `None` when Jueony cannot change it here.
    pub(crate) position: Option<jueony_editor_native::TablePosition>,
    /// The table's own border (종류, 굵기, 색); `None` when Jueony cannot change it here.
    pub(crate) border: Option<(u8, u8, [u8; 3])>,
}

/// The table and document version the dialog was opened on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TablePropertiesTarget {
    version: DocumentVersion,
    table: TableAddress,
}

impl Preview {
    /// The chosen table, or the top-level table holding the caret or the cell block.
    fn properties_table(&self) -> Option<TableAddress> {
        self.boxed_table().or_else(|| {
            let (path, _) = self.cell_view_location()?;
            path.owners().is_empty().then(|| path.root())
        })
    }

    /// The settings of the table 표/셀 속성 would open on.
    pub(crate) fn table_properties(&self) -> Option<(TablePropertiesTarget, TableProperties)> {
        let table = self.properties_table()?;
        let outer = self.editor.table_outer_margin(self.version, table).ok();
        let padding = self.editor.table_default_padding(self.version, table).ok();
        let pagination = self.editor.table_pagination(self.version, table).ok();
        let owner = BodyObjectAddress { anchor: table.anchor, control: table.control };
        let caption = self.editor.body_object_owners(self.version, table.anchor, BodyObjectStory::Caption)
            .is_ok_and(|owners| owners.contains(&owner));
        // Cells with different fills read as no shared fill.
        let fill = self.editor.table_fill(self.version, table).ok().flatten();
        let pattern = self.editor.table_fill_pattern(self.version, table).ok().flatten();
        let gradient = self.editor.table_fill_gradient(self.version, table).ok().flatten();
        let picture = self.editor.table_fill_picture(self.version, table).ok().flatten().map(|(mode, _)| mode);
        let numbering = self.editor.table_numbering(self.version, table).ok();
        let placement = self.editor.table_placement(self.version, table).ok();
        let cell_spacing = self.editor.table_cell_spacing(self.version, table).ok();
        let size = self.editor.table_size(self.version, table).ok();
        let protection = self.editor.table_protection(self.version, table).ok();
        let position = self.editor.table_position(self.version, table).ok();
        let border = self.editor.table_border(self.version, table).ok();
        Some((TablePropertiesTarget { version: self.version, table }, TableProperties { outer, padding, pagination, caption, fill, pattern, gradient, picture, numbering, placement, cell_spacing, size, protection, position, border }))
    }

    /// 개체 설명문 of the table 표/셀 속성 opened on; `None` when it cannot be read.
    pub(crate) fn table_description(&self, target: TablePropertiesTarget) -> Option<String> {
        self.editor.table_description(self.version, target.table).ok()
    }

    /// Sets 개체 설명문 after the dialog's other changes; the table stays chosen or the caret stays
    /// in its cell, as for those.
    pub(crate) fn apply_table_description(&mut self, table_of: TablePropertiesTarget, text: &str) -> Result<bool, DocumentError> {
        let table = table_of.table;
        if self.properties_table() != Some(table) {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_table_description(self.version, table, text)?;
        if version == self.version {
            return Ok(false);
        }
        let chosen = self.boxed_table().is_some();
        let cell = self.cell_focus.map(|focus| focus.caret);
        self.cancel_pending_input();
        self.box_selection = None;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        if let Some(caret) = cell.filter(|caret| self.editor.cell_caret_rect(self.version, *caret).is_ok()) {
            self.set_cell_selection(caret, caret.byte);
        } else if chosen {
            self.choose_table_again(table);
        }
        Ok(true)
    }

    /// 배경 그림: every cell shows `picture` (or keeps the one they show, for `None`), placed by
    /// 채우기 유형 `mode`; one edit after the other settings.
    pub(crate) fn apply_table_picture(&mut self, table_of: TablePropertiesTarget, picture: Option<&[u8]>, mode: u8) -> Result<bool, DocumentError> {
        let table = table_of.table;
        if self.properties_table() != Some(table) {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_table_fill_picture(self.version, table, picture, mode)?;
        if version == self.version {
            return Ok(false);
        }
        let chosen = self.boxed_table().is_some();
        let cell = self.cell_focus.map(|focus| focus.caret);
        self.cancel_pending_input();
        self.box_selection = None;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        if let Some(caret) = cell.filter(|caret| self.editor.cell_caret_rect(self.version, *caret).is_ok()) {
            self.set_cell_selection(caret, caret.byte);
        } else if chosen {
            self.choose_table_again(table);
        }
        Ok(true)
    }

    /// Chooses `table` with 개체 선택 again after an edit, as Hangul keeps it chosen.
    pub(super) fn choose_table_again(&mut self, table: TableAddress) {
        let owner = BodyObjectAddress { anchor: table.anchor, control: table.control };
        let Some(page) = self.page() else { return };
        let index = page.index;
        if let Some(found) = super::object_box::page_box_objects(page).into_iter().find(|(object, _)| *object == owner) {
            self.box_selection = Some((self.version, index, vec![found]));
        }
    }

    /// 표 뒤집기 on the chosen table or the one holding the caret; `flip` is the dialog's choice
    /// (줄 기준, 칸 기준, 줄/칸, 반시계 90도, 180도, 시계 90도). A chosen table stays chosen; from a
    /// cell the caret goes to the first cell.
    pub(crate) fn flip_properties_table(&mut self, flip: u8) -> Result<bool, DocumentError> {
        let table = self.properties_table().ok_or(DocumentError::Unsupported)?;
        let chosen = self.boxed_table().is_some();
        let version = self.editor.flip_table(self.version, table, flip)?;
        if version == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.box_selection = None;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        if chosen {
            self.choose_table_again(table);
        } else {
            let caret = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 };
            if self.editor.cell_caret_rect(self.version, caret).is_ok() {
                self.set_cell_selection(caret, 0);
            }
        }
        Ok(true)
    }

    /// 맨 앞으로 (Shift+PageUp) and 맨 뒤로 (Shift+PageDown) on a chosen table; it stays chosen.
    pub(crate) fn move_chosen_table_to_edge(&mut self, front: bool) -> Result<bool, DocumentError> {
        let table = self.boxed_table().ok_or(DocumentError::Unsupported)?;
        let version = self.editor.move_table_to_edge(self.version, table, front)?;
        if version == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.box_selection = None;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        self.choose_table_again(table);
        Ok(true)
    }

    /// 글 앞으로 (Shift+Home, `wrap` 2) and 글 뒤로 (Shift+End, `wrap` 3) on a chosen table: it
    /// floats with that 본문과의 배치 and stays chosen.
    pub(crate) fn place_chosen_table(&mut self, wrap: u8) -> Result<bool, DocumentError> {
        if self.boxed_table().is_none() {
            return Err(DocumentError::Unsupported);
        }
        let (target, before) = self.table_properties().ok_or(DocumentError::Unsupported)?;
        let placement = before.placement.ok_or(DocumentError::Unsupported)?;
        self.apply_table_properties(target, before, TableProperties { placement: Some((false, wrap)), ..before })
            .map(|changed| changed && placement != (false, wrap))
    }

    /// Applies what changed from `before` to `after`, each part as its own edit. Returns whether
    /// anything changed; the first part that cannot be applied stops the rest.
    pub(crate) fn apply_table_properties(
        &mut self, target: TablePropertiesTarget, before: TableProperties, after: TableProperties,
    ) -> Result<bool, DocumentError> {
        if target.version != self.version || self.properties_table() != Some(target.table) {
            return Err(DocumentError::StaleVersion);
        }
        let table = target.table;
        let mut version = self.version;
        let result = (|| {
            // Protection that comes off goes first and protection that goes on goes last, so the
            // other changes apply to an unprotected table.
            if let (Some(was), Some(will)) = (before.protection, after.protection) {
                let kept = (was.0 && will.0, was.1 && will.1);
                if kept != was {
                    version = self.editor.set_table_protection(version, table, kept)?;
                }
            }
            // The size goes first, so a narrower table can then take wider margins.
            if let (Some(size), true) = (after.size, after.size != before.size) {
                version = self.editor.set_table_size(version, table, size)?;
            }
            if let (Some(outer), true) = (after.outer, after.outer != before.outer) {
                version = self.editor.set_table_outer_margin(version, table, outer)?;
            }
            if let (Some(padding), true) = (after.padding, after.padding != before.padding) {
                version = self.editor.set_table_default_padding(version, table, padding)?;
            }
            if let (Some(pagination), true) = (after.pagination, after.pagination != before.pagination) {
                version = self.editor.set_table_pagination(version, table, pagination)?;
            }
            if after.picture.is_some() {
                // The picture goes in afterwards, through apply_table_picture.
            } else if let (Some(gradient), true) = (after.gradient, after.gradient != before.gradient) {
                version = self.editor.set_table_fill_gradient(version, table, gradient)?;
            } else if after.gradient.is_none()
                && (after.fill != before.fill || after.pattern != before.pattern || before.gradient.is_some() || before.picture.is_some())
            {
                version = match after.pattern {
                    Some(_) => self.editor.set_table_fill_pattern(version, table, after.fill, after.pattern)?,
                    None => self.editor.set_table_fill(version, table, after.fill)?,
                };
            }
            if let (Some(placement), true) = (after.placement, after.placement != before.placement) {
                version = self.editor.set_table_placement(version, table, placement)?;
            }
            // The position comes after the placement: a table floats before it can be placed.
            if let (Some(position), true) = (after.position, after.position != before.position) {
                version = self.editor.set_table_position(version, table, position)?;
            }
            if let (Some(spacing), true) = (after.cell_spacing, after.cell_spacing != before.cell_spacing) {
                version = self.editor.set_table_cell_spacing(version, table, spacing)?;
            }
            if let (Some(kind), true) = (after.numbering, after.numbering != before.numbering) {
                version = self.editor.set_table_numbering(version, table, kind)?;
            }
            if let (Some(border), true) = (after.border, after.border != before.border) {
                version = self.editor.set_table_border(version, table, border)?;
            }
            if after.caption && !before.caption {
                version = self.editor.edit_caption(version, BodyObjectAddress { anchor: table.anchor, control: table.control },
                    &jueony_editor_native::cell_looks::CaptionEdit::Place(1))?;
            }
            if let (Some(will), Some(was)) = (after.protection, before.protection) {
                if will != (was.0 && will.0, was.1 && will.1) {
                    version = self.editor.set_table_protection(version, table, will)?;
                }
            }
            Ok::<(), DocumentError>(())
        })();
        if version != self.version && matches!(self.cell_view_location(), Some((_, CellViewLocation::Block { .. }))) {
            self.show_cells_again(version, table);
        } else if version != self.version {
            // As in Hangul, the table stays chosen, or the caret stays in its cell.
            let chosen = self.boxed_table().is_some();
            let cell = self.cell_focus.map(|focus| focus.caret);
            self.cancel_pending_input();
            self.box_selection = None;
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
            if let Some(caret) = cell.filter(|caret| self.editor.cell_caret_rect(self.version, *caret).is_ok()) {
                self.set_cell_selection(caret, caret.byte);
            } else if chosen {
                self.choose_table_again(table);
            }
        }
        result.map(|()| version != target.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::TablePageBreak;

    #[test]
    fn table_properties_read_and_apply_margins_breaks_fill_and_caption() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let (target, before) = preview.table_properties().expect("the caret's table");
        assert!(!before.caption);
        assert_eq!(before.fill, None);
        let after = TableProperties {
            outer: Some([0, 0, 567, 283]),
            padding: Some([283, 283, 141, 141]),
            pagination: before.pagination.map(|pagination| TablePagination { page_break: TablePageBreak::None, ..pagination }),
            caption: true,
            fill: Some([255, 255, 0]),
            placement: Some((false, 2)),
            cell_spacing: Some(141),
            protection: before.protection,
            position: before.position.map(|position| jueony_editor_native::TablePosition { horz_align: 1, vert_offset: 567, ..position }),
            border: Some((2, 3, [200, 30, 30])),
            pattern: Some((6, [20, 40, 160])),
            gradient: None,
            picture: None,
            numbering: Some(3),
            size: before.size.map(|(width, height)| (jueony_editor_native::PageLength(width.0 - 2000), jueony_editor_native::PageLength(height.0 * 2))),
        };
        assert_eq!(preview.apply_table_properties(target, before, after), Ok(true));
        // The caret left the table; choose it again through its first cell.
        let table = target.table;
        let caret = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 };
        preview.set_cell_selection(caret, 0).unwrap();
        let (again, read) = preview.table_properties().unwrap();
        assert_eq!(read, after);
        assert_eq!(preview.apply_table_properties(again, read, read), Ok(false), "nothing to change");
        assert_eq!(preview.apply_table_properties(target, read, before), Err(DocumentError::StaleVersion), "an old target");
    }

    #[test]
    fn a_gradient_applies_reads_back_and_clears() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let (target, before) = preview.table_properties().unwrap();
        assert_eq!(before.gradient, None);
        let gradient = jueony_editor_native::TableGradient {
            start: [255, 255, 255], end: [0, 0, 128], kind: 1, angle: 90, center_x: 50, center_y: 50, blur: 0, blur_center: 50,
        };
        let after = TableProperties { gradient: Some(gradient), ..before };
        assert_eq!(preview.apply_table_properties(target, before, after), Ok(true));
        let table = target.table;
        let caret = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 };
        preview.set_cell_selection(caret, 0).unwrap();
        let (again, read) = preview.table_properties().unwrap();
        assert_eq!((read.gradient, read.fill), (Some(gradient), None));
        // 색 채우기 없음 takes the gradation away.
        assert_eq!(preview.apply_table_properties(again, read, TableProperties { gradient: None, ..read }), Ok(true));
        preview.set_cell_selection(caret, 0).unwrap();
        assert_eq!(preview.table_properties().unwrap().1.gradient, None);
    }

    #[test]
    fn a_picture_fill_applies_moves_and_clears() {
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
            0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
            120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
            0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let (target, before) = preview.table_properties().unwrap();
        assert_eq!(before.picture, None);
        assert_eq!(preview.apply_table_picture(target, Some(PNG), 5), Ok(true));
        let (again, read) = preview.table_properties().expect("the caret stays in the table");
        assert_eq!(read.picture, Some(5));
        assert_eq!(preview.apply_table_picture(again, None, 6), Ok(true), "only the placement");
        let (again, read) = preview.table_properties().unwrap();
        assert_eq!(read.picture, Some(6));
        // Unticking 그림 takes the picture away.
        assert_eq!(preview.apply_table_properties(again, read, TableProperties { picture: None, ..read }), Ok(true));
        let caret = CellTextPosition { paragraph: CellParagraph { table: target.table, row: 0, column: 0, paragraph: 0 }, byte: 0 };
        preview.set_cell_selection(caret, 0).unwrap();
        assert_eq!(preview.table_properties().unwrap().1.picture, None);
    }


    #[test]
    fn flipping_from_a_cell_moves_the_rows_and_leaves_the_caret_in_the_first_cell() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        assert!(preview.insert_character('가'));
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        assert_eq!(preview.flip_properties_table(0), Ok(true));
        let text = |preview: &Preview, row| preview.editor.cell_paragraph(preview.version, CellParagraph { table, row, column: 0, paragraph: 0 }).unwrap().to_owned();
        assert_eq!((text(&preview, 0), text(&preview, 1)), (String::new(), "가".to_owned()));
        let caret = preview.cell_focus.expect("the caret stays in the table").caret.paragraph;
        assert_eq!((caret.row, caret.column), (0, 0));
    }

    #[test]
    fn a_protected_table_greys_its_sizes_and_opens_up_again() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let (target, before) = preview.table_properties().unwrap();
        assert_eq!(before.protection, Some((false, false)));
        let protected = TableProperties { protection: Some((true, true)), ..before };
        assert_eq!(preview.apply_table_properties(target, before, protected), Ok(true));
        // A protected table is reached by choosing it, as in Hangul.
        let cells = preview.page().unwrap().table_cells.clone();
        let left = cells.iter().map(|cell| cell.bounds.x).fold(f64::MAX, f64::min) - 2.0;
        let top = cells.iter().map(|cell| cell.bounds.y).fold(f64::MAX, f64::min) - 2.0;
        let right = cells.iter().map(|cell| cell.bounds.x + cell.bounds.width).fold(f64::MIN, f64::max) + 2.0;
        let bottom = cells.iter().map(|cell| cell.bounds.y + cell.bounds.height).fold(f64::MIN, f64::max) + 2.0;
        if preview.table_properties().is_none() {
            assert_eq!(preview.select_objects_in_box((left, top), (right, bottom), false), 1);
        }
        let (target, read) = preview.table_properties().unwrap();
        assert_eq!(read.protection, Some((true, true)));
        assert_eq!(read.size, None, "a protected table's size is not offered");
        // Taking protection off and widening the margins in one go: the protection comes off first.
        let open = TableProperties { protection: Some((false, false)), ..read };
        assert_eq!(preview.apply_table_properties(target, read, open), Ok(true));
        assert!(preview.table_properties().unwrap().1.size.is_some());
    }

    #[test]
    fn a_description_goes_on_after_the_other_settings() {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let (target, _) = preview.table_properties().unwrap();
        assert_eq!(preview.table_description(target).as_deref(), Some(""));
        assert_eq!(preview.apply_table_description(target, "월별 실적"), Ok(true));
        let (target, _) = preview.table_properties().expect("the caret stays in the table");
        assert_eq!(preview.table_description(target).as_deref(), Some("월별 실적"));
    }
}
