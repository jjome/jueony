//! 개체 선택's box: drag on a page to choose the pictures, equations, text boxes, rectangles and
//! tables in it, then delete them together.

use super::Preview;
use jueony_editor_native::{BodyObjectAddress, DocumentError, DocumentPage, EditReceipt, PageRect, TextPosition};

/// Every object on `page` that 개체 선택 can choose, once each, with its bounds there. A table's
/// bounds are those of all its cells.
pub(crate) fn page_box_objects(page: &DocumentPage) -> Vec<(BodyObjectAddress, PageRect)> {
    let mut objects: Vec<(BodyObjectAddress, PageRect)> = Vec::new();
    let mut add = |owner: BodyObjectAddress, bounds: PageRect| {
        match objects.iter_mut().find(|(known, _)| *known == owner) {
            Some((_, known)) => *known = union(*known, bounds),
            None => objects.push((owner, bounds)),
        }
    };
    for picture in &page.pictures {
        if let Some(owner) = picture.owner {
            add(owner, picture.bounds);
        }
    }
    for equation in &page.equations {
        add(equation.owner, equation.bounds);
    }
    for text_box in &page.text_boxes {
        add(text_box.owner, text_box.bounds);
    }
    for text_box in &page.rotated_text_boxes {
        add(text_box.owner, text_box.bounds);
    }
    let rectangles = page.basic_rectangle.iter()
        .chain(page.basic_rectangle_pair.iter().flatten())
        .chain(page.basic_rectangle_triple.iter().flatten())
        .chain(page.basic_rectangle_set.iter());
    for rectangle in rectangles {
        add(rectangle.owner, rectangle.bounds);
    }
    // 타원, 직선 and other drawn shapes: their box, a line's from end to end.
    for (shape, owner) in page.simple_shapes.iter().zip(&page.simple_shape_owners) {
        let Some(owner) = *owner else { continue };
        let points: Vec<(f64, f64)> = match shape {
            jueony_editor_native::PageSimpleShape::Ellipse { bounds, .. } => {
                vec![(bounds.x, bounds.y), (bounds.x + bounds.width, bounds.y + bounds.height)]
            }
            jueony_editor_native::PageSimpleShape::Line { from, to, .. } => vec![*from, *to],
            jueony_editor_native::PageSimpleShape::Path { points, .. } | jueony_editor_native::PageSimpleShape::Mark { points, .. } => points.clone(),
        };
        let (Some(left), Some(top)) = (points.iter().map(|p| p.0).reduce(f64::min), points.iter().map(|p| p.1).reduce(f64::min)) else { continue };
        let right = points.iter().map(|p| p.0).fold(left, f64::max);
        let bottom = points.iter().map(|p| p.1).fold(top, f64::max);
        // A level or upright line still gets a box one point thick, so it can be chosen.
        add(owner, PageRect { x: left, y: top, width: (right - left).max(1.0), height: (bottom - top).max(1.0) });
    }
    for cell in &page.table_cells {
        add(BodyObjectAddress { anchor: cell.table.anchor, control: cell.table.control }, cell.bounds);
    }
    objects.retain(|(_, bounds)| bounds.width > 0.0 && bounds.height > 0.0);
    objects
}

pub(crate) fn union(a: PageRect, b: PageRect) -> PageRect {
    let (left, top) = (a.x.min(b.x), a.y.min(b.y));
    let (right, bottom) = ((a.x + a.width).max(b.x + b.width), (a.y + a.height).max(b.y + b.height));
    PageRect { x: left, y: top, width: right - left, height: bottom - top }
}

/// Whether an object with `bounds` is chosen by a box: fully inside it, or with `partial`
/// (일부분 선택만으로 개체 전체 선택) touching it at all.
pub(crate) fn chosen_by_box(bounds: PageRect, (left, top, right, bottom): (f64, f64, f64, f64), partial: bool) -> bool {
    if partial {
        bounds.x <= right && bounds.x + bounds.width >= left && bounds.y <= bottom && bounds.y + bounds.height >= top
    } else {
        bounds.x >= left && bounds.x + bounds.width <= right && bounds.y >= top && bounds.y + bounds.height <= bottom
    }
}

impl Preview {
    /// Chooses the objects a box from (x0, y0) to (x1, y1) on the shown page takes; returns how
    /// many. None chosen leaves any earlier choice as it was.
    pub(crate) fn select_objects_in_box(&mut self, (x0, y0): (f64, f64), (x1, y1): (f64, f64), partial: bool) -> usize {
        let Some(page) = self.page() else { return 0 };
        let index = page.index;
        let area = (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
        let mut chosen: Vec<(BodyObjectAddress, PageRect)> = self.box_page_objects().into_iter()
            .filter(|(_, bounds)| chosen_by_box(*bounds, area, partial)).collect();
        // What is in a chosen table or box goes with it; inside one cell the objects there are chosen.
        if chosen.iter().any(|(owner, _)| !owner.is_inner()) {
            chosen.retain(|(owner, _)| !owner.is_inner());
        } else {
            let outer = |inner: PageRect, other: PageRect| inner != other && chosen_by_box(inner, (other.x, other.y, other.x + other.width, other.y + other.height), false);
            let all = chosen.clone();
            chosen.retain(|(_, bounds)| !all.iter().any(|(_, other)| outer(*bounds, *other)));
        }
        let Some(&(last, _)) = chosen.last() else { return 0 };
        let caret = TextPosition { paragraph: last.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            return 0;
        }
        let count = chosen.len();
        self.box_selection = Some((self.version, index, chosen));
        self.show_notice(format!("개체 {count}개를 선택했습니다. Delete로 지우고 Esc로 선택을 풉니다."));
        count
    }

    /// Whether 개체 선택's box holds objects of this version and page.
    pub(crate) fn has_box_selection(&self) -> bool {
        self.box_selection.as_ref().is_some_and(|(version, index, chosen)| {
            *version == self.version && !chosen.is_empty() && self.page().is_some_and(|page| page.index == *index)
        })
    }

    /// The chosen objects' bounds, for the renderer's selection outlines.
    pub(crate) fn box_selection_bounds(&self) -> Vec<PageRect> {
        if !self.has_box_selection() {
            return Vec::new();
        }
        self.box_selection.as_ref().map(|(_, _, chosen)| chosen.iter().map(|(_, bounds)| *bounds).collect()).unwrap_or_default()
    }

    pub(crate) fn clear_box_selection(&mut self) {
        self.box_selection = None;
    }

    /// 지우기 on the box: every chosen object goes as one undo step.
    pub(crate) fn delete_box_objects(&mut self) -> Result<usize, DocumentError> {
        if !self.has_box_selection() {
            return Err(DocumentError::InvalidRange);
        }
        let Some((_, _, chosen)) = self.box_selection.take() else { return Err(DocumentError::InvalidRange) };
        let owners: Vec<BodyObjectAddress> = chosen.iter().map(|(owner, _)| *owner).collect();
        self.cancel_pending_input();
        let version = self.editor.delete_body_objects(self.version, &owners)?;
        let first = owners.iter().map(|owner| owner.anchor).min_by_key(|anchor| (anchor.section, anchor.index)).unwrap_or(self.caret.paragraph);
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: first, byte: 0 } }));
        self.show_notice(format!("개체 {}개를 지웠습니다.", owners.len()));
        Ok(owners.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_takes_what_is_inside_or_with_partial_what_it_touches() {
        let bounds = PageRect { x: 10.0, y: 10.0, width: 20.0, height: 20.0 };
        assert!(chosen_by_box(bounds, (0.0, 0.0, 40.0, 40.0), false));
        assert!(!chosen_by_box(bounds, (0.0, 0.0, 20.0, 40.0), false), "half inside");
        assert!(chosen_by_box(bounds, (0.0, 0.0, 20.0, 40.0), true), "touched");
        assert!(!chosen_by_box(bounds, (31.0, 0.0, 40.0, 40.0), true), "beside");
    }

    #[test]
    fn boxed_tables_are_chosen_outlined_and_deleted_together() {
        let mut preview = Preview::new().unwrap();
        for index in 0..2 {
            // A table on an empty paragraph leaves the next paragraph for the second one.
            let at = TextPosition { paragraph: jueony_editor_native::Paragraph { section: 0, index }, byte: 0 };
            let made = preview.editor.insert_table_with_width(preview.version, at, 1, 2, jueony_editor_native::PageLength(20_000)).unwrap();
            preview.apply_edit(Ok(EditReceipt { version: made.version, caret: at }));
        }
        let page = preview.page().unwrap();
        let objects = page_box_objects(page);
        assert_eq!(objects.len(), 2, "{objects:?}");
        let size = page.size;
        let whole = ((size.x, size.y), (size.x + size.width, size.y + size.height));
        let first = objects[0].1;
        // Half of the first table only: none whole, one touched.
        let half = ((first.x - 1.0, first.y - 1.0), (first.x + first.width / 2.0, first.y + first.height + 1.0));
        assert_eq!(preview.select_objects_in_box(half.0, half.1, false), 0);
        assert_eq!(preview.select_objects_in_box(half.0, half.1, true), 1);
        assert_eq!(preview.select_objects_in_box(whole.1, whole.0, false), 2, "dragged either way");
        assert!(preview.has_ordered_object_selection());
        assert_eq!(preview.ordered_object_bounds().len(), 2);
        assert_eq!(preview.delete_box_objects(), Ok(2));
        assert!(page_box_objects(preview.page().unwrap()).is_empty());
        assert!(!preview.has_box_selection());
        preview.restore_history(false);
        assert_eq!(page_box_objects(preview.page().unwrap()).len(), 2, "one undo brings both back");
    }

    #[test]
    fn drawn_ellipses_and_lines_are_boxed_and_deleted_too() {
        let mut preview = Preview::new().unwrap();
        preview.insert_shape(2, "").unwrap();
        preview.insert_shape(3, "").unwrap();
        let page = preview.page().unwrap();
        assert_eq!(page.simple_shapes.len(), page.simple_shape_owners.len());
        let objects = page_box_objects(page);
        assert_eq!(objects.len(), 2, "{objects:?} from {:?}", page.simple_shape_owners);
        let size = page.size;
        assert_eq!(preview.select_objects_in_box((size.x, size.y), (size.x + size.width, size.y + size.height), false), 2);
        assert_eq!(preview.delete_box_objects(), Ok(2));
        assert!(page_box_objects(preview.page().unwrap()).is_empty());
    }

    /// Hangul 2024 (12-14, COM): 캡션 넣기 on a chosen picture or equation puts "그림 n" or
    /// "수식 n" under it, each kind counting on its own (fixture `hangul-object-captions-before`
    /// is Hangul's document before the captions). Ctrl+N,C does the same on a clicked picture and
    /// equation here, as one edit each that one undo takes back.
    #[test]
    fn ctrl_n_c_captions_a_chosen_picture_and_equation_with_one_undo_each() {
        let hwp: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engine/rhwp-wrap/tests/fixtures/hangul-object-captions-before.hwp"));
        let hwpx: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../engine/rhwp-wrap/tests/fixtures/hangul-object-captions-before.hwpx"));
        for (format, extension, fixture) in [("Hwp", "hwp", hwp), ("Hwpx", "hwpx", hwpx)] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("captions.{extension}"));
            std::fs::write(&source, fixture).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source).unwrap();
            let texts = |preview: &Preview| -> Vec<String> {
                preview.page().unwrap().text.iter().map(|run| run.text.trim().to_owned()).filter(|text| !text.is_empty()).collect()
            };
            let has = |preview: &Preview, word: &str| texts(preview).iter().any(|text| text.contains(word));
            let center = |bounds: PageRect| (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            assert!(!has(&preview, "그림") && !has(&preview, "수식"), "{format:?}: no captions yet");

            let picture = center(preview.page().unwrap().pictures[0].bounds);
            assert!(preview.begin_text_drag(picture.0, picture.1).is_some(), "{format:?}");
            assert!(preview.caption_target().is_some(), "{format:?}: the clicked picture is the target");
            let before = preview.document_version();
            assert_eq!(preview.insert_caption(), Ok(()), "{format:?}");
            assert!(!preview.is_current_version(before), "{format:?}: an edit");
            assert!(texts(&preview).iter().any(|text| text == "그림 1" || text == "그림"), "{format:?}: {:?}", texts(&preview));
            let picture = center(preview.page().unwrap().pictures[0].bounds);
            assert!(preview.begin_text_drag(picture.0, picture.1).is_some(), "{format:?}");
            assert!(preview.insert_caption().is_err(), "{format:?}: a picture takes one caption");

            let after_picture = texts(&preview);
            let equation = center(preview.page().unwrap().equations[0].bounds);
            assert!(preview.begin_text_drag(equation.0, equation.1).is_some(), "{format:?}");
            assert!(preview.selected_equation().is_some(), "{format:?}");
            assert_eq!(preview.insert_caption(), Ok(()), "{format:?}");
            assert!(has(&preview, "수식"), "{format:?}: {:?}", texts(&preview));
            preview.restore_history(false);
            assert_eq!(texts(&preview), after_picture, "{format:?}: one undo takes the equation's caption back");
            preview.restore_history(false);
            assert!(!has(&preview, "그림"), "{format:?}: and one more the picture's");
        }
    }
}

impl Preview {
    /// The one table 개체 선택's box holds, when that is all it holds (Hangul's 표를 선택한 상태).
    pub(crate) fn boxed_table(&self) -> Option<jueony_editor_native::TableAddress> {
        if !self.has_box_selection() {
            return None;
        }
        let (_, _, chosen) = self.box_selection.as_ref()?;
        let [(owner, _)] = chosen.as_slice() else { return None };
        self.page()?.table_cells.iter()
            .find(|cell| cell.table.anchor == owner.anchor && cell.table.control == owner.control)
            .map(|cell| cell.table)
    }

    /// The one object 캡션 넣기 works on, as Hangul's 개체를 선택한 상태: a chosen picture,
    /// equation, text box or rectangle, the one object 개체 선택's box holds, or a chosen table
    /// or the table holding the caret.
    pub(crate) fn caption_target(&self) -> Option<BodyObjectAddress> {
        let page = self.page()?;
        let focus = |chosen: Option<(jueony_editor_native::DocumentVersion, u32, BodyObjectAddress)>| {
            chosen.filter(|(version, index, _)| *version == self.version && *index == page.index).map(|(_, _, owner)| owner)
        };
        focus(self.picture_focus)
            .or_else(|| self.selected_equation().map(|equation| equation.owner))
            .or_else(|| focus(self.text_box_focus))
            .or_else(|| self.selected_rectangle().map(|(rectangle, _)| rectangle.owner))
            .or_else(|| {
                if !self.has_box_selection() {
                    return None;
                }
                match self.box_selection.as_ref()?.2.as_slice() {
                    [(owner, _)] => Some(*owner),
                    _ => None,
                }
            })
            .or_else(|| self.chosen_inner_object())
            .or_else(|| self.cell_focus.map(|cell| {
                let table = cell.caret.paragraph.table;
                BodyObjectAddress { anchor: table.anchor, control: table.control }
            }))
    }

    /// 캡션 넣기 (Ctrl+N,C) on the chosen object or the table holding the caret: a caption under
    /// it reading Hangul's default, 표, 그림 or 수식 by the object's 번호 종류 and its number.
    pub(crate) fn insert_caption(&mut self) -> Result<(), DocumentError> {
        let object = self.caption_target().ok_or(DocumentError::Unsupported)?;
        if self.editor.caption_state(self.version, object)?.is_some() {
            return Err(DocumentError::Unsupported);
        }
        let version = self.editor.edit_caption(self.version, object, &jueony_editor_native::cell_looks::CaptionEdit::Place(1))?;
        self.cancel_pending_input();
        self.box_selection = None;
        self.clear_pointer_object_focus();
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: object.anchor, byte: 0 } }));
        self.show_notice("개체 아래에 캡션을 넣었습니다.");
        Ok(())
    }

    /// F5 on a chosen table: its first cell as a cell block (첫째 셀 선택).
    pub(crate) fn select_boxed_table_first_cell(&mut self) -> bool {
        let Some(table) = self.boxed_table() else { return false };
        let paragraph = jueony_editor_native::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let caret = jueony_editor_native::CellTextPosition { paragraph, byte: 0 };
        if self.editor.cell_caret_rect(self.version, caret).is_err() || self.set_cell_selection(caret, 0).is_none() {
            return false;
        }
        self.box_selection = None;
        self.toggle_cell_block()
    }
}
