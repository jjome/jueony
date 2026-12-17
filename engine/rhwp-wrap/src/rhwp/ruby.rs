//! 덧말 넣기·고치기·지우기: a 본말 with small text over or under it (Hangul's 입력 > 덧말 넣기).
//!
//! Hangul 2024 (12-14, a private COM instance running `DutmalChars` with its `Dutmal` parameter
//! set, fixture `hangul-ruby.*`): the 본말 lives only in the control (`tdut` / `hp:dutmal`), the
//! paragraph text keeps an eight-unit slot for it, and the dialog's insert stores size ratio 0
//! (half size), option 0, style 0 and alignment 가운데 (3 in HWP, `CENTER` in HWPX). The engine
//! draws it and gives its line the height Hangul gives (`renderer::ruby_layout`).

use ::rhwp::model::control::{Control, Ruby};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::DocumentCore;

use super::{body_paragraph, typable_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, BodyRuby, CellParagraph, CellRuby, CellTextPosition, CellTextRange, EditDocumentError, TableAddress, TextPosition, TextRange};

/// The 덧말 controls at text scalar `scalar` of `paragraph`, in control order. Their slots come
/// before the character at `scalar`, so the core puts text typed at `scalar` after them.
pub(super) fn rubies_at(paragraph: &Paragraph, scalar: usize) -> Vec<usize> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter(|(_, (control, position))| matches!(control, Control::Ruby(_)) && *position == scalar)
        .map(|(index, _)| index)
        .collect()
}

/// Moves the 덧말 controls `indices` (in control order) of `target` to text scalar `scalar`,
/// after whatever already sits there, keeping their order.
pub(super) fn move_rubies(core: &mut DocumentCore, target: BodyParagraph, indices: &[usize], scalar: usize) -> Result<(), EditDocumentError> {
    if indices.is_empty() {
        return Ok(());
    }
    let failed = |_| EditDocumentError::EditFailed;
    let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::EditFailed)?;
    let rubies = indices.iter().map(|&index| match paragraph.controls.get(index) {
        Some(Control::Ruby(ruby)) => Ok(ruby.clone()),
        _ => Err(EditDocumentError::EditFailed),
    }).collect::<Result<Vec<_>, _>>()?;
    let links = super::control_codes::field_ids(core, target);
    for &index in indices.iter().rev() {
        core.delete_control_native(target.section, target.paragraph, index).map_err(failed)?;
    }
    for ruby in rubies {
        core.insert_ruby_native(target.section, target.paragraph, scalar, ruby).map_err(failed)?;
    }
    super::control_codes::repoint_field_ranges(core, target, &links)
}

/// HWP5 표 151's 가운데, which Hangul's 덧말 넣기 always stores.
const CENTER: u8 = 3;

/// The 덧말 Hangul's dialog makes for `main` and `ruby`; None when either is blank or holds a
/// control character.
fn new_ruby(main: &str, ruby: &str, below: bool, style: u16) -> Option<Ruby> {
    let usable = |text: &str| !text.trim().is_empty() && !text.chars().any(char::is_control);
    (usable(main) && usable(ruby)).then(|| Ruby {
        main_text: main.to_owned(),
        ruby_text: ruby.to_owned(),
        pos_type: u8::from(below),
        align: CENTER,
        sz_ratio: 0,
        option: 0,
        style_id_ref: style,
    })
}

/// 고치기 keeps what the dialog does not show (정렬, 크기 비율, 옵션); true when nothing the
/// dialog shows changed either.
fn keep_hidden_settings(old: &Ruby, control: &mut Ruby) -> bool {
    control.align = old.align;
    control.sz_ratio = old.sz_ratio;
    control.option = old.option;
    old.main_text == control.main_text && old.ruby_text == control.ruby_text && old.pos_type == control.pos_type
        && old.style_id_ref == control.style_id_ref
}

fn byte_at(text: &str, scalar: usize) -> usize {
    text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
}

/// A paragraph of a body table's cell where 덧말 넣기 works: an unprotected,
/// horizontal cell (a merged one named by its first row and column) whose paragraph holds only
/// text and 덧말. Gives the cell's index.
fn ruby_cell_paragraph(core: &DocumentCore, target: CellParagraph) -> Result<(usize, &Paragraph), EditDocumentError> {
    let table = super::body_table(core, target.table).ok_or(EditDocumentError::ParagraphNotFound)?;
    if table.common.locked {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let (index, cell) = super::caret_cell(table, target.row, target.column)?;
    let paragraph = cell.paragraphs.get(target.paragraph).ok_or(EditDocumentError::ParagraphNotFound)?;
    let plain = paragraph.controls.is_empty() || super::sources::supports_ruby_cell_paragraph(paragraph);
    if !super::sources::supports_cell_source(cell) || !plain || !paragraph.field_ranges.is_empty()
        || super::has_unmapped_annotations(paragraph)
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((index, paragraph))
}

impl EngineDocument {
    pub(crate) fn body_rubies(&self, target: BodyParagraph) -> Vec<BodyRuby> {
        let Some(paragraph) = body_paragraph(&self.core, target) else { return Vec::new() };
        paragraph.controls.iter().zip(paragraph.control_text_positions()).filter_map(|(control, position)| match control {
            Control::Ruby(ruby) => Some(BodyRuby {
                at: TextPosition { paragraph: target, byte: byte_at(&paragraph.text, position) },
                main: ruby.main_text.clone(),
                ruby: ruby.ruby_text.clone(),
                below: ruby.pos_type == 1,
                style: ruby.style_id_ref,
            }),
            _ => None,
        }).collect()
    }

    /// The control index and text scalar of the first 덧말 at the caret `at`.
    fn ruby_at(&self, at: TextPosition) -> Result<(usize, usize), EditDocumentError> {
        let paragraph = body_paragraph(&self.core, at.paragraph).ok_or(EditDocumentError::ParagraphNotFound)?;
        let scalar = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
            .find(|(_, (control, position))| matches!(control, Control::Ruby(_)) && *position == scalar)
            .map(|(index, _)| (index, scalar))
            .ok_or(EditDocumentError::InvalidRange)
    }

    /// The 덧말 the dialog describes, refused when `style` names no style of the document.
    fn dialog_ruby(&self, main: &str, ruby: &str, below: bool, style: u16) -> Result<Ruby, EditDocumentError> {
        if usize::from(style) >= self.core.document().doc_info.styles.len().max(1) {
            return Err(EditDocumentError::InvalidRange);
        }
        new_ruby(main, ruby, below, style).ok_or(EditDocumentError::InvalidRange)
    }

    pub(super) fn insert_ruby(&mut self, range: TextRange, main: &str, ruby: &str, below: bool, style: u16) -> Result<AppliedEdit, EditDocumentError> {
        let control = self.dialog_ruby(main, ruby, below, style)?;
        let target = range.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &range.bytes)?;
        if range.bytes.start > range.bytes.end {
            return Err(EditDocumentError::InvalidRange);
        }
        let start = paragraph.text.get(..range.bytes.start).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let count = paragraph.text.get(range.bytes.clone()).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let before = self.body_rubies(target).len();
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            if count > 0 {
                core.delete_text_native(target.section, target.paragraph, start, count).map_err(|_| EditDocumentError::EditFailed)?;
            }
            core.insert_ruby_native(target.section, target.paragraph, start, control).map_err(|_| EditDocumentError::EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)
        })?;
        if self.body_rubies(target).len() != before + 1 {
            return Err(EditDocumentError::EditFailed);
        }
        Ok(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: Some(TextPosition { paragraph: target, byte: range.bytes.start }),
        })
    }

    pub(super) fn edit_ruby(&mut self, at: TextPosition, main: &str, ruby: &str, below: bool, style: u16) -> Result<AppliedEdit, EditDocumentError> {
        let mut control = self.dialog_ruby(main, ruby, below, style)?;
        let (index, scalar) = self.ruby_at(at)?;
        let target = at.paragraph;
        if let Some(Control::Ruby(old)) = body_paragraph(&self.core, target).and_then(|paragraph| paragraph.controls.get(index)) {
            if keep_hidden_settings(old, &mut control) {
                return Ok(AppliedEdit { changed: false, affected_from: target, insertion_end: Some(at) });
            }
        }
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditDocumentError::EditFailed)?;
            core.insert_ruby_native(target.section, target.paragraph, scalar, control).map_err(|_| EditDocumentError::EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: Some(at) })
    }

    pub(super) fn remove_ruby(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let (index, scalar) = self.ruby_at(at)?;
        let target = at.paragraph;
        let main = match body_paragraph(&self.core, target).and_then(|paragraph| paragraph.controls.get(index)) {
            Some(Control::Ruby(ruby)) => ruby.main_text.clone(),
            _ => return Err(EditDocumentError::EditFailed),
        };
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditDocumentError::EditFailed)?;
            core.insert_text_native(target.section, target.paragraph, scalar, &main).map_err(|_| EditDocumentError::EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: Some(TextPosition { paragraph: target, byte: at.byte + main.len() }),
        })
    }

    /// Backspace right after or Delete right before a 덧말, once Hangul's question is answered
    /// 지움 (12-14): the 덧말 goes together with its 본말, and the caret stays where it sat.
    pub(super) fn delete_ruby(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let (index, _) = self.ruby_at(at)?;
        let target = at.paragraph;
        let text = body_paragraph(&self.core, target).map(|paragraph| paragraph.text.clone()).ok_or(EditDocumentError::ParagraphNotFound)?;
        let before = self.body_rubies(target).len();
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditDocumentError::EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)
        })?;
        let kept = body_paragraph(&self.core, target).is_some_and(|paragraph| paragraph.text == text);
        if !kept || self.body_rubies(target).len() + 1 != before {
            return Err(EditDocumentError::EditFailed);
        }
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: Some(at) })
    }

    /// Typing with the caret right before the 덧말 at `at` (12-14, a private Hangul COM instance:
    /// X typed before 漢字 in 앞漢字뒤 gives 앞X漢字뒤, the caret stays before the 덧말, and one
    /// 되돌리기 takes it back). The text is typed as at any caret, which puts it after the 덧말,
    /// and the 덧말 then moves after it, as one edit.
    pub(super) fn type_before_ruby(&mut self, at: TextPosition, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        let (index, scalar) = self.ruby_at(at)?;
        if text.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = at.paragraph;
        let following: Vec<usize> = body_paragraph(&self.core, target).map(|paragraph| rubies_at(paragraph, scalar))
            .unwrap_or_default().into_iter().filter(|&control| control >= index).collect();
        let end = scalar + text.chars().count();
        self.prune_checkpoints();
        let snapshot = self.core.save_snapshot_native();
        let range = TextRange { paragraph: target, bytes: at.byte..at.byte };
        let result = self.replace_text_with_rollback(range, text, Some(snapshot)).and_then(|edit| {
            Self::apply_with_rollback(&mut self.core, snapshot, |core| {
                move_rubies(core, target, &following, end)?;
                let moved = body_paragraph(core, target).map_or(0, |paragraph| rubies_at(paragraph, end).len());
                if moved < following.len() {
                    return Err(EditDocumentError::EditFailed);
                }
                Ok(edit)
            })
        });
        self.core.discard_snapshot_native(snapshot);
        result
    }

    pub(crate) fn cell_rubies(&self, target: CellParagraph) -> Vec<CellRuby> {
        let Some(table) = super::body_table(&self.core, target.table) else { return Vec::new() };
        let Ok((_, cell)) = super::caret_cell(table, target.row, target.column) else { return Vec::new() };
        let Some(paragraph) = cell.paragraphs.get(target.paragraph) else { return Vec::new() };
        paragraph.controls.iter().zip(paragraph.control_text_positions()).filter_map(|(control, position)| match control {
            Control::Ruby(ruby) => Some(CellRuby {
                at: CellTextPosition { paragraph: target, byte: byte_at(&paragraph.text, position) },
                main: ruby.main_text.clone(),
                ruby: ruby.ruby_text.clone(),
                below: ruby.pos_type == 1,
                style: ruby.style_id_ref,
            }),
            _ => None,
        }).collect()
    }

    /// The cell index, control index and text scalar of the first 덧말 at the cell caret `at`.
    fn cell_ruby_at(&self, at: CellTextPosition) -> Result<(usize, usize, usize, Ruby), EditDocumentError> {
        let (cell, paragraph) = ruby_cell_paragraph(&self.core, at.paragraph)?;
        let scalar = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
            .find_map(|(index, (control, position))| match control {
                Control::Ruby(ruby) if position == scalar => Some((cell, index, scalar, ruby.clone())),
                _ => None,
            })
            .ok_or(EditDocumentError::InvalidRange)
    }

    /// 덧말 넣기 in a cell (Hangul 2024, 12-14: a 덧말 put in a cell is stored and drawn as in the
    /// body, and its line grows the same way). The selection in `range` becomes the 덧말.
    pub(crate) fn insert_cell_ruby(
        &mut self, range: CellTextRange, main: &str, ruby: &str, below: bool, style: u16,
    ) -> Result<CellTextPosition, EditDocumentError> {
        let control = self.dialog_ruby(main, ruby, below, style)?;
        let target = range.paragraph;
        let (cell, paragraph) = ruby_cell_paragraph(&self.core, target)?;
        if range.bytes.start > range.bytes.end {
            return Err(EditDocumentError::InvalidRange);
        }
        let start = paragraph.text.get(..range.bytes.start).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let count = paragraph.text.get(range.bytes.clone()).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        if paragraph.control_text_positions().iter().any(|&slot| start < slot && slot < start + count) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let expected = {
            let mut text = paragraph.text.clone();
            text.replace_range(range.bytes.clone(), "");
            text
        };
        let before = self.cell_rubies(target).len();
        let TableAddress { anchor, control: table } = target.table;
        self.atomic_edit(|core| {
            let failed = |_| EditDocumentError::EditFailed;
            if count > 0 {
                core.delete_text_in_cell_native(anchor.section, anchor.paragraph, table, cell, target.paragraph, start, count).map_err(failed)?;
            }
            core.insert_ruby_in_cell_native(anchor.section, anchor.paragraph, table, cell, target.paragraph, start, control).map_err(failed)?;
            Ok(())
        })?;
        let text = ruby_cell_paragraph(&self.core, target).map(|(_, paragraph)| paragraph.text.clone());
        if self.cell_rubies(target).len() != before + 1 || text.ok() != Some(expected) {
            return Err(EditDocumentError::EditFailed);
        }
        Ok(CellTextPosition { paragraph: target, byte: range.bytes.start })
    }

    pub(crate) fn edit_cell_ruby(
        &mut self, at: CellTextPosition, main: &str, ruby: &str, below: bool, style: u16,
    ) -> Result<CellTextPosition, EditDocumentError> {
        let mut control = self.dialog_ruby(main, ruby, below, style)?;
        let (cell, index, _, old) = self.cell_ruby_at(at)?;
        if keep_hidden_settings(&old, &mut control) {
            return Ok(at);
        }
        let TableAddress { anchor, control: table } = at.paragraph.table;
        self.atomic_edit(|core| {
            core.set_ruby_in_cell_native(anchor.section, anchor.paragraph, table, cell, at.paragraph.paragraph, index, control)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })?;
        Ok(at)
    }

    /// 덧말 지우기 in a cell: the 덧말 goes and its 본말 stays as text, the caret after it.
    pub(crate) fn remove_cell_ruby(&mut self, at: CellTextPosition) -> Result<CellTextPosition, EditDocumentError> {
        let (cell, index, scalar, old) = self.cell_ruby_at(at)?;
        let TableAddress { anchor, control: table } = at.paragraph.table;
        let row = at.paragraph.paragraph;
        self.atomic_edit(|core| {
            let failed = |_| EditDocumentError::EditFailed;
            core.delete_ruby_in_cell_native(anchor.section, anchor.paragraph, table, cell, row, index).map_err(failed)?;
            core.insert_text_in_cell_native(anchor.section, anchor.paragraph, table, cell, row, scalar, &old.main_text).map_err(failed)?;
            Ok(())
        })?;
        Ok(CellTextPosition { paragraph: at.paragraph, byte: at.byte + old.main_text.len() })
    }

    /// 덧말을 지움 in a cell: the 덧말 goes with its 본말, the text stays as it was.
    pub(crate) fn delete_cell_ruby(&mut self, at: CellTextPosition) -> Result<(), EditDocumentError> {
        let (cell, index, _, _) = self.cell_ruby_at(at)?;
        let text = ruby_cell_paragraph(&self.core, at.paragraph)?.1.text.clone();
        let TableAddress { anchor, control: table } = at.paragraph.table;
        self.atomic_edit(|core| {
            core.delete_ruby_in_cell_native(anchor.section, anchor.paragraph, table, cell, at.paragraph.paragraph, index)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })?;
        let kept = ruby_cell_paragraph(&self.core, at.paragraph).is_ok_and(|(_, paragraph)| paragraph.text == text);
        kept.then_some(()).ok_or(EditDocumentError::EditFailed)
    }

    /// Where the caret is drawn on each side of the 덧말 at `at` (its 본말 box's left and right
    /// edges on the caret's line). Both sides share one text position, so the engine draws only
    /// one of them for `at`.
    pub(crate) fn ruby_caret_sides(&self, at: TextPosition) -> Option<(crate::CaretRect, crate::CaretRect)> {
        let (index, _) = self.ruby_at(at).ok()?;
        let main = match body_paragraph(&self.core, at.paragraph)?.controls.get(index)? {
            Control::Ruby(ruby) => ruby.main_text.clone(),
            _ => return None,
        };
        let caret = self.caret_rect(at).ok()?;
        let owner = at.paragraph;
        self.ruby_sides_beside(&main, caret, f64::INFINITY, |run| {
            run.cell_context.is_none() && run.section_index == Some(owner.section) && run.para_index == Some(owner.paragraph)
        })
    }

    /// The cell caret's two sides of the 덧말 at `at`, as [`Self::ruby_caret_sides`] gives them in
    /// the body (12-15: the cell caret keeps a side of a 덧말 like the body caret).
    pub(crate) fn cell_ruby_caret_sides(&self, at: CellTextPosition) -> Option<(crate::CaretRect, crate::CaretRect)> {
        let (cell, _, _, ruby) = self.cell_ruby_at(at).ok()?;
        let caret = self.cell_caret_rect(at).ok()?;
        let target = at.paragraph;
        // The 본말 drawn in this very cell paragraph; the caret is drawn on one of its edges.
        self.ruby_sides_beside(&ruby.main_text, caret, 2.0, |run| {
            run.section_index == Some(target.table.anchor.section)
                && run.cell_context.as_ref().is_some_and(|context| {
                    context.parent_para_index == target.table.anchor.paragraph && !context.in_textbox
                        && matches!(context.path.as_slice(), [entry] if entry.control_index == target.table.control
                            && entry.cell_index == cell && entry.cell_para_index == target.paragraph)
                })
        })
    }

    /// The 본말 box drawn on `caret`'s line by the runs `owned` picks, nearest the caret (within
    /// `reach` DIPs of one edge), as the caret on its left and right edges.
    fn ruby_sides_beside(
        &self, main: &str, caret: crate::CaretRect, reach: f64,
        owned: impl Fn(&::rhwp::renderer::render_tree::TextRunNode) -> bool,
    ) -> Option<(crate::CaretRect, crate::CaretRect)> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType, TextRunNode};

        fn collect(node: &RenderNode, owned: &dyn Fn(&TextRunNode) -> bool, out: &mut Vec<(String, f64, f64, f64, f64)>) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if run.char_start.is_none() && owned(run) {
                    out.push((run.text.clone(), node.bbox.x, node.bbox.width, node.bbox.y, node.bbox.height));
                }
            }
            for child in &node.children {
                collect(child, owned, out);
            }
        }

        let tree = self.core.build_page_render_tree(caret.page_index).ok()?;
        let mut runs = Vec::new();
        collect(&tree.root, &owned, &mut runs);
        let line = (caret.y, caret.y + caret.height);
        // Each 본말 is drawn as its pieces in order; find the box on the caret's line that touches
        // the caret.
        let mut best: Option<(f64, f64, f64)> = None;
        for start in 0..runs.len() {
            let mut joined = String::new();
            for end in start..runs.len() {
                joined.push_str(&runs[end].0);
                if !main.starts_with(&joined) {
                    break;
                }
                if joined != main {
                    continue;
                }
                let (left, right) = (runs[start].1, runs[end].1 + runs[end].2);
                let (top, bottom) = (runs[start].3, runs[start].3 + runs[start].4);
                if bottom < line.0 || top > line.1 {
                    break;
                }
                let distance = (left - caret.x).abs().min((right - caret.x).abs());
                if best.is_none_or(|(_, _, nearest)| distance < nearest) {
                    best = Some((left, right, distance));
                }
                break;
            }
        }
        let (left, right, _) = best.filter(|(_, _, nearest)| *nearest <= reach)?;
        Some((crate::CaretRect { x: left, ..caret }, crate::CaretRect { x: right, ..caret }))
    }

    /// Typing with the cell caret right before the 덧말 at `at` (as in the body, 12-14): `text`
    /// goes in front of it and the caret stays before it, as one edit.
    pub(crate) fn type_before_cell_ruby(&mut self, at: CellTextPosition, text: &str) -> Result<CellTextPosition, EditDocumentError> {
        self.cell_ruby_at(at)?;
        if text.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let range = CellTextRange { paragraph: at.paragraph, bytes: at.byte..at.byte };
        self.atomic_edit(|core| Self::replace_cell_text_beside(core, range, text, false)).map(|edit| edit.caret)
    }
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::control::Control;
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

    use crate::{new_document, open_document, BodyParagraph, BodyRuby, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby.hwpx");

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    /// Text runs on page 0: (text, x, y of the baseline, font size), in DIPs.
    fn runs(node: &RenderNode, out: &mut Vec<(String, f64, f64, f64)>) {
        if let RenderNodeType::TextRun(run) = &node.node_type {
            out.push((run.text.clone(), node.bbox.x, node.bbox.y + run.baseline, run.style.font_size));
        }
        for child in &node.children {
            runs(child, out);
        }
    }

    fn page_runs(document: &crate::Document) -> Vec<(String, f64, f64, f64)> {
        let tree = document.inner.core.build_page_render_tree(0).unwrap();
        let mut out = Vec::new();
        runs(&tree.root, &mut out);
        out
    }

    fn find<'a>(runs: &'a [(String, f64, f64, f64)], text: &str, nth: usize) -> &'a (String, f64, f64, f64) {
        runs.iter().filter(|run| run.0 == text).nth(nth).unwrap_or_else(|| panic!("{text} #{nth} in {runs:#?}"))
    }

    fn near(actual: f64, expected: f64, slack: f64, what: &str) {
        assert!((actual - expected).abs() <= slack, "{what}: {actual:.2} vs {expected:.2}");
    }

    fn segs(document: &crate::Document, paragraph: usize) -> Vec<(i32, i32, i32, i32)> {
        document.inner.core.document().sections[0].paragraphs[paragraph].line_segs.iter()
            .map(|seg| (seg.line_height.max(seg.text_height), seg.text_height, seg.baseline_distance, seg.line_spacing)).collect()
    }

    #[test]
    fn hanguls_ruby_records_read_the_same_from_hwp_and_hwpx() {
        for bytes in [HWP, HWPX] {
            let document = open_document(bytes).unwrap();
            let rubies = |paragraph| document.body_rubies(body(paragraph));
            assert_eq!(rubies(1), [BodyRuby { at: TextPosition { paragraph: body(1), byte: "앞".len() }, main: "가".into(), ruby: "가나".into(), below: false, style: 0 }]);
            assert_eq!(rubies(7)[0].main, "漢字");
            assert!(rubies(7)[0].below);
            let paragraphs = &document.inner.core.document().sections[0].paragraphs;
            let ruby = |paragraph: usize, index: usize| match paragraphs[paragraph].controls.iter().filter(|control| matches!(control, Control::Ruby(_))).nth(index) {
                Some(Control::Ruby(ruby)) => (ruby.align, ruby.sz_ratio, ruby.option, ruby.style_id_ref, ruby.pos_type),
                _ => panic!("no ruby in paragraph {paragraph}"),
            };
            // 가운데 is 3 in both files, 왼쪽 1, 오른쪽 2; 크기 비율 0 except the 80% one.
            assert_eq!(ruby(1, 0), (3, 0, 0, 0, 0));
            assert_eq!(ruby(5, 0).0, 1);
            assert_eq!(ruby(6, 0).0, 2);
            assert_eq!(ruby(8, 0), (3, 80, 0, 0, 1));
            assert_eq!((ruby(10, 0).4, ruby(10, 1).4), (0, 1));
            assert_eq!(paragraphs[1].text, "앞뒤");
            assert_eq!(paragraphs[1].char_offsets, [0, 9]);
        }
    }

    #[test]
    fn hanguls_ruby_survives_saving_as_either_format() {
        for bytes in [HWP, HWPX] {
            let document = open_document(bytes).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let saved = document.encode(format).unwrap();
                let reopened = open_document(&saved).unwrap();
                for paragraph in 1..13 {
                    assert_eq!(reopened.body_rubies(body(paragraph)), document.body_rubies(body(paragraph)), "{format:?} paragraph {paragraph}");
                }
                if format == DocumentFormat::Hwpx {
                    let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&saved).unwrap().read_file("Contents/section0.xml").unwrap();
                    // Hangul's own element, attribute for attribute.
                    assert!(section.contains(r#"<hp:t>앞</hp:t><hp:dutmal posType="TOP" szRatio="0" option="0" styleIDRef="0" align="CENTER"><hp:mainText>가</hp:mainText><hp:subText>가나</hp:subText></hp:dutmal><hp:t>뒤</hp:t>"#), "{section}");
                    assert!(section.contains(r#"<hp:dutmal posType="TOP" szRatio="0" option="0" styleIDRef="0" align="LEFT">"#));
                    assert!(section.contains(r#"<hp:dutmal posType="BOTTOM" szRatio="80" option="0" styleIDRef="0" align="CENTER"><hp:mainText>漢字</hp:mainText>"#));
                }
            }
        }
    }

    /// Positions measured on Hangul's 300 dpi page image, in DIPs (÷ 3.125): the 본말 takes its
    /// own width in the line, the 덧말 sits right over or under its box at half size.
    #[test]
    fn hanguls_ruby_is_drawn_where_hangul_draws_it() {
        for bytes in [HWP, HWPX] {
            let document = open_document(bytes).unwrap();
            let runs = page_runs(&document);
            let size = 1000.0 / 75.0;
            // Line 2 (paragraph 1) starts at 1600 HWPUNIT under line 1's top (132.28 DIP);
            // its baseline is 1350 down, the 본말 starts after "앞".
            let top = 132.28 + 1600.0 / 75.0;
            let main = find(&runs, "가", 0);
            let before = find(&runs, "앞", 0);
            near(main.2, top + 18.0, 0.05, "본말 baseline");
            near(main.3, size, 0.01, "본말 size");
            let ruby = find(&runs, "가나", 0);
            near(ruby.3, size / 2.0, 0.01, "덧말 size");
            near(ruby.2, top + 0.85 * size / 2.0, 0.05, "덧말 baseline on the line top");
            near(ruby.1, main.1, 0.5, "덧말 as wide as its 본말 starts with it");
            assert!(main.1 > before.1 + 12.0, "본말 after 앞: {main:?} {before:?}");
            // 뒤 is drawn after the 본말: the run after the 앞 run starts past the 본말.
            let after = runs.iter().find(|run| run.0 == "뒤" && (run.2 - main.2).abs() < 0.1).unwrap_or_else(|| panic!("{runs:#?}"));
            near(after.1, main.1 + size, 0.6, "뒤 after the 본말");
            // Paragraph 7: 한자 under 漢字, centred; Hangul's ink 417-456 px of 漢字 at 398.7-482.
            let below = find(&runs, "한자", 0);
            let hanja = find(&runs, "漢字", 0);
            near(below.2 - hanja.2, 0.15 * size + 0.85 * size / 2.0, 0.05, "아래 덧말 baseline");
            near(below.1 - hanja.1, (2.0 * size - size) / 2.0, 0.6, "아래 덧말 centred");
            // Paragraph 5 (왼쪽) and 6 (오른쪽) squeeze 가나다라 to the 본말's width.
            let left = find(&runs, "가나다라", 1);
            let right = find(&runs, "가나다라", 2);
            near(left.1, right.1, 0.01, "squeezed 덧말 starts with its 본말");
            near(left.3, size / 2.0 * 0.75, 0.01, "75% size when halving is not enough");
        }
    }

    #[test]
    fn inserting_a_ruby_gives_hanguls_line_and_keeps_typing() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        let at = |byte| TextPosition { paragraph, byte };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        let before = segs(&document, 0);
        assert!(document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: " ", ruby: "한자", below: false, style: 0 }).is_err());
        let applied = document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 0 }).unwrap();
        assert_eq!(applied.insertion_end, Some(at(3)));
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "앞뒤");
        assert_eq!(document.body_rubies(paragraph), [BodyRuby { at: at(3), main: "漢字".into(), ruby: "한자".into(), below: false, style: 0 }]);
        // Hangul's line for 10pt 160%: 1000 high becomes 1500 with the baseline at 1350, spacing 900.
        assert_eq!(before, [(1000, 1000, 850, 600)]);
        assert_eq!(segs(&document, 0), [(1500, 1500, 1350, 900)]);
        let runs = page_runs(&document);
        let main = find(&runs, "漢字", 0);
        let ruby = find(&runs, "한자", 0);
        near(ruby.2 - main.2, -(0.85 * 1000.0 + 500.0) / 75.0 + 0.85 * 500.0 / 75.0, 0.05, "위 덧말");
        // Typing after it goes after the 본말, and the caret is drawn there.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 6..6 }, replacement: "다" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "앞뒤다");
        let caret = document.caret_rect(at(3)).unwrap();
        let end = document.caret_rect(at("앞뒤다".len())).unwrap();
        assert!(end.x > caret.x, "{caret:?} {end:?}");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_rubies(paragraph), document.body_rubies(paragraph), "{format:?}");
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "앞뒤다");
        }
        // Under it: 10pt grows to Hangul's 1408 (908 + 500, each a multiple of 4).
        document.apply(DocumentEdit::EditRuby { at: at(3), main: "漢字", ruby: "한자", below: true, style: 0 }).unwrap();
        assert!(document.body_rubies(paragraph)[0].below);
        assert_eq!(segs(&document, 0), [(1408, 1408, 850, 844)]);
    }

    #[test]
    fn a_selection_becomes_the_ruby_and_removing_keeps_its_main_text() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        let at = |byte| TextPosition { paragraph, byte };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가漢字나" }).unwrap();
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..9 }, main: "漢字", ruby: "한자", below: false, style: 0 }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가나");
        assert_eq!(document.body_rubies(paragraph)[0].at, at(3));
        // An edit over the 덧말 itself is refused; next to it, it is not.
        assert!(document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..6 }, replacement: "" }).is_err());
        document.apply(DocumentEdit::EditRuby { at: at(3), main: "漢子", ruby: "한자", below: false, style: 0 }).unwrap();
        assert_eq!(document.body_rubies(paragraph)[0].main, "漢子");
        // Enter after 가 takes the 덧말 to the new line with 나; joining brings it back.
        document.apply(DocumentEdit::SplitParagraph { at: at(3) }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가");
        assert_eq!(document.body_rubies(body(1)).len() + document.body_rubies(paragraph).len(), 1);
        document.apply(DocumentEdit::JoinParagraphs { first: paragraph }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가나");
        assert_eq!(document.body_rubies(paragraph)[0].at, at(3));
        assert!(document.apply(DocumentEdit::RemoveRuby { at: at(0) }).is_err());
        let applied = document.apply(DocumentEdit::RemoveRuby { at: at(3) }).unwrap();
        assert_eq!(applied.insertion_end, Some(at(9)));
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가漢子나");
        assert!(document.body_rubies(paragraph).is_empty());
        assert_eq!(segs(&document, 0), [(1000, 1000, 850, 600)]);
    }

    #[test]
    fn a_ruby_alone_in_its_paragraph_is_drawn() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 0..0 }, main: "본말", ruby: "덧말", below: false, style: 0 }).unwrap();
        assert_eq!(segs(&document, 0), [(1500, 1500, 1350, 900)]);
        let runs = page_runs(&document);
        let main = find(&runs, "본말", 0);
        let ruby = find(&runs, "덧말", 0);
        // 덧말 is half as wide as 본말 and centred over it.
        near(ruby.1 - main.1, (2.0 - 1.0) * 1000.0 / 75.0 / 2.0, 0.5, "덧말 over 본말");
        assert!(ruby.2 < main.2);
        // Typing right after it, at the end of the paragraph, goes after it.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "다" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "다");
        assert_eq!(document.body_rubies(paragraph)[0].at.byte, 0);
        let runs = page_runs(&document);
        assert!(find(&runs, "다", 0).1 > find(&runs, "본말", 0).1 + 20.0, "{runs:#?}");
        let mut text_after = new_document(NewDocument::default()).unwrap();
        text_after.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞" }).unwrap();
        text_after.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "본말", ruby: "덧말", below: false, style: 0 }).unwrap();
        text_after.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 3..3 }, replacement: "뒤" }).unwrap();
        assert_eq!(text_after.body_rubies(paragraph)[0].at.byte, 3);
        let runs = page_runs(&text_after);
        assert!(find(&runs, "뒤", 0).1 > find(&runs, "본말", 0).1 + 20.0, "{runs:#?}");
    }

    #[test]
    fn typing_before_a_ruby_goes_before_it_as_in_hangul() {
        // Hangul 2024 (12-14, a private COM instance): in 앞漢字뒤 X typed right before the 덧말
        // gives 앞X漢字뒤 with the caret still before it, Y typed right after it gives 앞X漢字Y뒤,
        // and 앞 chosen and typed over with Q gives Q漢字뒤.
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        let at = |byte| TextPosition { paragraph, byte };
        let rubies = |document: &crate::Document| document.body_rubies(paragraph).iter().map(|ruby| ruby.at.byte).collect::<Vec<_>>();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 0 }).unwrap();
        let main_before = find(&page_runs(&document), "漢字", 0).1;
        assert!(document.apply(DocumentEdit::TypeBeforeRuby { at: at(0), text: "X" }).is_err());
        assert!(document.apply(DocumentEdit::TypeBeforeRuby { at: at(3), text: "" }).is_err());
        let applied = document.apply(DocumentEdit::TypeBeforeRuby { at: at(3), text: "X" }).unwrap();
        assert_eq!(applied.insertion_end, Some(at(4)));
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "앞X뒤");
        assert_eq!(rubies(&document), [4]);
        let main = find(&page_runs(&document), "漢字", 0).1;
        assert!(main > main_before + 3.0, "X is drawn before the 본말: {main_before} -> {main}");
        // The caret is still before it, so more typing goes there too.
        document.apply(DocumentEdit::TypeBeforeRuby { at: at(4), text: "가" }).unwrap();
        assert_eq!((document.paragraph_text(paragraph).unwrap(), rubies(&document)), ("앞X가뒤", vec![7]));
        // After it, plain typing goes after it.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 7..7 }, replacement: "Y" }).unwrap();
        assert_eq!((document.paragraph_text(paragraph).unwrap(), rubies(&document)), ("앞X가Y뒤", vec![7]));
        // A block ending at it is typed over before it, one starting at it after it.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..7 }, replacement: "Q" }).unwrap();
        assert_eq!((document.paragraph_text(paragraph).unwrap(), rubies(&document)), ("QY뒤", vec![1]));
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 1..2 }, replacement: "R" }).unwrap();
        assert_eq!((document.paragraph_text(paragraph).unwrap(), rubies(&document)), ("QR뒤", vec![1]));
        assert_eq!(document.body_rubies(paragraph)[0].main, "漢字");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "QR뒤", "{format:?}");
            assert_eq!(reopened.body_rubies(paragraph), document.body_rubies(paragraph), "{format:?}");
        }
        // A 덧말 opening or ending its paragraph.
        let mut alone = new_document(NewDocument::default()).unwrap();
        alone.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 0..0 }, main: "字", ruby: "자", below: false, style: 0 }).unwrap();
        alone.apply(DocumentEdit::TypeBeforeRuby { at: at(0), text: "Z" }).unwrap();
        assert_eq!((alone.paragraph_text(paragraph).unwrap(), rubies(&alone)), ("Z", vec![1]));
        alone.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 1..1 }, replacement: "끝" }).unwrap();
        assert_eq!((alone.paragraph_text(paragraph).unwrap(), rubies(&alone)), ("Z끝", vec![1]));
        let mut last = new_document(NewDocument::default()).unwrap();
        last.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞" }).unwrap();
        last.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "甲", ruby: "갑", below: false, style: 0 }).unwrap();
        last.apply(DocumentEdit::TypeBeforeRuby { at: at(3), text: "W" }).unwrap();
        assert_eq!((last.paragraph_text(paragraph).unwrap(), rubies(&last)), ("앞W", vec![4]));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&last.encode(format).unwrap()).unwrap();
            assert_eq!((reopened.paragraph_text(paragraph).unwrap(), rubies(&reopened)), ("앞W", vec![4]), "{format:?}");
        }
    }

    #[test]
    fn deleting_a_ruby_takes_its_main_text_too_and_saves_so() {
        // Hangul 2024 (12-14): Backspace right after or Delete right before a 덧말 asks
        // "[덧말] 을 지울까요?" (지움/취소); 지움 leaves "앞뒤" with no 본말.
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        let at = |byte| TextPosition { paragraph, byte };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 0 }).unwrap();
        // The caret on each side of it: its 본말 box's edges, the engine's own caret on one of them.
        let caret = document.caret_rect(at(3)).unwrap();
        let (before, after) = document.ruby_caret_sides(at(3)).expect("both sides");
        let main = find(&page_runs(&document), "漢字", 0).1;
        near(before.x, main, 0.01, "before");
        assert!(after.x > before.x + 20.0, "{before:?} {after:?}");
        // The engine draws the caret for the shared position before the 본말 (rounded to 0.1).
        near(caret.x, before.x, 0.1, "engine caret");
        assert_eq!(document.ruby_caret_sides(at(0)), None);
        assert!(document.apply(DocumentEdit::DeleteRuby { at: at(0) }).is_err());
        let applied = document.apply(DocumentEdit::DeleteRuby { at: at(3) }).unwrap();
        assert_eq!(applied.insertion_end, Some(at(3)));
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "앞뒤");
        assert!(document.body_rubies(paragraph).is_empty());
        assert_eq!(segs(&document, 0), [(1000, 1000, 850, 600)]);
        assert!(page_runs(&document).iter().all(|run| run.0 != "漢字" && run.0 != "한자"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.body_rubies(paragraph).is_empty(), "{format:?}");
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "앞뒤", "{format:?}");
        }
    }

    const STYLE_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-style-cell.hwp");
    const STYLE_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-style-cell.hwpx");

    /// The fixture's 2×2 table (body paragraph 12) and one of its cells' first paragraph.
    fn fixture_cell(document: &crate::Document, row: u16, column: u16) -> crate::CellParagraph {
        let anchor = body(12);
        let control = document.inner.core.document().sections[0].paragraphs[12].controls.iter()
            .position(|control| matches!(control, Control::Table(_))).expect("the fixture's table");
        crate::CellParagraph { table: crate::TableAddress { anchor, control }, row, column, paragraph: 0 }
    }

    fn cell_segs(document: &crate::Document, cell: crate::CellParagraph) -> Vec<(i32, i32, i32, i32)> {
        let paragraph = &document.inner.core.document().sections[0].paragraphs[cell.table.anchor.paragraph];
        let Control::Table(table) = &paragraph.controls[cell.table.control] else { panic!("no table") };
        let index = table.cell_index_at(cell.row, cell.column).unwrap();
        table.cells[index].paragraphs[cell.paragraph].line_segs.iter()
            .map(|seg| (seg.line_height.max(seg.text_height), seg.text_height, seg.baseline_distance, seg.line_spacing)).collect()
    }

    /// Hangul 2024 (12-14, a private COM instance, `DutmalChars` with `StyleNo` and in a table
    /// made by `TableCreate`): the chosen style is stored as `styleIDRef` (its index in the style
    /// list), and 덧말 go into cells as into the body.
    #[test]
    fn hanguls_ruby_styles_and_cell_rubies_read_and_save_in_both_formats() {
        for bytes in [STYLE_HWP, STYLE_HWPX] {
            let document = open_document(bytes).unwrap();
            let styles: Vec<u16> = (1..=9).map(|paragraph| document.body_rubies(body(paragraph))[0].style).collect();
            assert_eq!(styles, [0, 1, 2, 12, 13, 14, 16, 17, 21]);
            assert_eq!(document.body_rubies(body(10)).iter().map(|ruby| ruby.style).collect::<Vec<_>>(), [0, 17]);
            let first = fixture_cell(&document, 0, 0);
            assert_eq!(document.cell_rubies(first), [crate::CellRuby {
                at: crate::CellTextPosition { paragraph: first, byte: "칸앞".len() },
                main: "漢字".into(), ruby: "한자".into(), below: false, style: 0,
            }]);
            let second = document.cell_rubies(fixture_cell(&document, 0, 1));
            assert_eq!((second[0].below, second[0].style, second[0].at.byte), (true, 17, "칸".len()));
            assert_eq!(document.cell_rubies(fixture_cell(&document, 1, 1))[0].main, "本");
            assert!(document.cell_rubies(fixture_cell(&document, 1, 0)).is_empty());
            // Typing goes on around a 덧말 in a cell, as in the body.
            assert_eq!(document.cell_paragraph_text(first).unwrap(), "칸앞칸뒤");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let saved = document.encode(format).unwrap();
                let reopened = open_document(&saved).unwrap();
                for paragraph in 1..=11 {
                    assert_eq!(reopened.body_rubies(body(paragraph)), document.body_rubies(body(paragraph)), "{format:?} {paragraph}");
                }
                for (row, column) in [(0, 0), (0, 1), (1, 1)] {
                    let cell = fixture_cell(&document, row, column);
                    assert_eq!(reopened.cell_rubies(cell), document.cell_rubies(cell), "{format:?} {row},{column}");
                }
                if format == DocumentFormat::Hwpx {
                    let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&saved).unwrap().read_file("Contents/section0.xml").unwrap();
                    assert!(section.contains(r#"<hp:dutmal posType="BOTTOM" szRatio="0" option="0" styleIDRef="17" align="CENTER"><hp:mainText>漢字</hp:mainText>"#), "{section}");
                }
            }
        }
    }

    /// Hangul draws every 덧말 of the fixture with its 본말's character shape whatever style it
    /// names (300 dpi page image: the 덧말 over 앞가나뒤 with style 0, 1, 2, 12, 13, 14, 16, 17
    /// and 21 are the same pixels; 18 차례 제목, blue 16pt 돋움, still draws black). The 덧말 in the
    /// red 15pt bold line is red and bold. In a cell the line grows as in the body.
    #[test]
    fn a_rubys_style_does_not_change_how_it_is_drawn_and_cells_draw_it() {
        let document = open_document(STYLE_HWPX).unwrap();
        let runs = page_runs(&document);
        let tree = document.inner.core.build_page_render_tree(0).unwrap();
        let mut styled = Vec::new();
        fn collect(node: &RenderNode, out: &mut Vec<(String, String, f64, u32, bool)>) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if run.text == "덧말글" {
                    out.push((run.text.clone(), run.style.font_family.clone(), run.style.font_size, run.style.color, run.style.bold));
                }
            }
            for child in &node.children {
                collect(child, out);
            }
        }
        collect(&tree.root, &mut styled);
        assert_eq!(styled.len(), 12, "{styled:#?}");
        for run in &styled[1..9] {
            assert_eq!((&run.1, run.2, run.3, run.4), (&styled[0].1, styled[0].2, styled[0].3, styled[0].4), "{styled:#?}");
        }
        // 빨가나강가나끝: both 덧말 (style 0 and 17) are red, bold and half of 15pt.
        for run in &styled[9..11] {
            assert!(run.4 && run.3 != styled[0].3, "{run:?}");
            near(run.2, 1500.0 / 75.0 / 2.0, 0.01, "덧말 of 15pt");
        }
        // The cell 덧말 sits over its 본말 at half size.
        let main = find(&runs, "漢字", 0);
        let ruby = find(&runs, "한자", 0);
        near(ruby.3, main.3 / 2.0, 0.01, "cell 덧말 size");
        assert!(ruby.2 < main.2 - 5.0, "{ruby:?} {main:?}");
    }

    #[test]
    fn a_ruby_goes_into_a_cell_with_its_style_and_comes_out_again() {
        let mut document = open_document(STYLE_HWPX).unwrap();
        let cell = fixture_cell(&document, 1, 0);
        let at = |byte| crate::CellTextPosition { paragraph: cell, byte };
        let range = |bytes| crate::CellTextRange { paragraph: cell, bytes };
        assert_eq!(cell_segs(&document, cell), [(1000, 1000, 850, 600)]);
        document.replace_cell_text(range(0..0), "앞뒤").unwrap();
        // A style the document lacks is refused; 18 is 차례 제목.
        assert!(document.insert_cell_ruby(range(3..3), "漢字", "한자", false, 99).is_err());
        assert_eq!(document.insert_cell_ruby(range(3..3), "漢字", "한자", false, 18).unwrap(), at(3));
        assert_eq!(document.cell_paragraph_text(cell).unwrap(), "앞뒤");
        assert_eq!(document.cell_rubies(cell), [crate::CellRuby { at: at(3), main: "漢字".into(), ruby: "한자".into(), below: false, style: 18 }]);
        // Hangul's cell line with a 덧말 over it: 1500 high, baseline 1350, spacing 900.
        assert_eq!(cell_segs(&document, cell), [(1500, 1500, 1350, 900)]);
        // The caret still works in the cell, and typing goes on after the 덧말.
        let before = document.cell_caret_rect(at(3)).unwrap();
        document.replace_cell_text(range(6..6), "다").unwrap();
        assert_eq!(document.cell_paragraph_text(cell).unwrap(), "앞뒤다");
        let end = document.cell_caret_rect(at("앞뒤다".len())).unwrap();
        assert!(end.x > before.x + 20.0, "{before:?} {end:?}");
        // An edit over the 덧말 itself is refused.
        assert!(document.replace_cell_text(range(0..6), "").is_err());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.cell_rubies(cell), document.cell_rubies(cell), "{format:?}");
            assert_eq!(reopened.cell_paragraph_text(cell).unwrap(), "앞뒤다", "{format:?}");
        }
        // 고치기 under it: Hangul's 1408 line, spacing 844.
        document.change_cell_ruby(at(3), Some(("漢字", "한자", true, 0))).unwrap();
        assert_eq!((document.cell_rubies(cell)[0].below, document.cell_rubies(cell)[0].style), (true, 0));
        assert_eq!(cell_segs(&document, cell), [(1408, 1408, 850, 844)]);
        assert!(document.change_cell_ruby(at(0), Some(("漢字", "한자", true, 0))).is_err());
        // 덧말 지우기 keeps the 본말 as text, the caret after it.
        assert_eq!(document.change_cell_ruby(at(3), None).unwrap(), at(9));
        assert_eq!(document.cell_paragraph_text(cell).unwrap(), "앞漢字뒤다");
        assert!(document.cell_rubies(cell).is_empty());
        assert_eq!(cell_segs(&document, cell), [(1000, 1000, 850, 600)]);
        // A selection becomes the 덧말; 덧말을 지움 takes the 본말 with it.
        document.insert_cell_ruby(range(3..9), "漢字", "한자", false, 0).unwrap();
        assert_eq!(document.cell_paragraph_text(cell).unwrap(), "앞뒤다");
        assert!(document.delete_cell_ruby(at(0)).is_err());
        document.delete_cell_ruby(at(3)).unwrap();
        assert_eq!(document.cell_paragraph_text(cell).unwrap(), "앞뒤다");
        assert!(document.cell_rubies(cell).is_empty());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.cell_rubies(cell).is_empty(), "{format:?}");
            assert_eq!(reopened.cell_paragraph_text(cell).unwrap(), "앞뒤다", "{format:?}");
        }
    }

    #[test]
    fn the_dialogs_style_is_stored_and_kept_by_edits() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        let at = |byte| TextPosition { paragraph, byte };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        assert!(document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 999 }).is_err());
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 2 }).unwrap();
        assert_eq!(document.body_rubies(paragraph)[0].style, 2);
        // Only the style changing is still a change.
        let applied = document.apply(DocumentEdit::EditRuby { at: at(3), main: "漢字", ruby: "한자", below: false, style: 1 }).unwrap();
        assert!(applied.changed);
        assert_eq!(document.body_rubies(paragraph)[0].style, 1);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_rubies(paragraph), document.body_rubies(paragraph), "{format:?}");
        }
    }

    const SIZES_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-sizes.hwp");
    const SIZES_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-sizes.hwpx");

    /// A paragraph's first line as stored: (vertpos, vertsize, textheight, baseline, spacing).
    fn raw_seg(document: &crate::Document, paragraph: usize) -> (i32, i32, i32, i32, i32) {
        let seg = &document.inner.core.document().sections[0].paragraphs[paragraph].line_segs[0];
        (seg.vertical_pos, seg.line_height, seg.text_height, seg.baseline_distance, seg.line_spacing)
    }

    /// Hangul 2024's own lines (12-15, a private COM instance, fixture `hangul-ruby-sizes.*`:
    /// 漢字 with 한자 under it at 8, 9, 10, 11, 12, 13, 15, 20, 25 and 30pt (paragraphs 1–10) and at
    /// 30, 60, 80, 100 and 120 % of 10pt (11–15), over it at 30, 80 and 100 % (16–18) and at 8 and
    /// 12pt (19, 20)). The line keeps its `vertsize` at the 본말's height; only its text height,
    /// baseline and spacing grow, in steps of 4, and the next line comes after the grown text
    /// height. Laid out again, Jueony's lines are Hangul's.
    #[test]
    fn ruby_lines_keep_their_height_and_grow_their_text_height_as_hangul_does() {
        let hangul = open_document(SIZES_HWPX).unwrap();
        let stored: Vec<_> = (1..=20).map(|paragraph| raw_seg(&hangul, paragraph)).collect();
        assert_eq!(stored[0], (1600, 800, 1128, 680, 676));
        assert_eq!(stored[1], (3404, 900, 1264, 765, 760));
        assert_eq!(stored[2], (5428, 1000, 1408, 850, 844));
        assert_eq!(stored[18], (57736, 800, 1200, 1080, 720));
        // The HWP that Hangul saved alongside holds the same lines.
        let hwp = open_document(SIZES_HWP).unwrap();
        assert_eq!((1..=20).map(|paragraph| raw_seg(&hwp, paragraph)).collect::<Vec<_>>(), stored);
        let mut document = open_document(SIZES_HWPX).unwrap();
        for paragraph in 1..=20 {
            let range = |bytes| TextRange { paragraph: body(paragraph), bytes };
            document.apply(DocumentEdit::ReplaceText { range: range(0..0), replacement: "x" }).unwrap();
            document.apply(DocumentEdit::ReplaceText { range: range(0..1), replacement: "" }).unwrap();
        }
        for (index, expected) in stored.iter().enumerate() {
            let paragraph = index + 1;
            // Over the 본말 at 30, 80 and 100 % (16–18) the baseline is Hangul's 1144, 1656 and
            // 1860 too, not 0.85 × 본말 + 덧말 (12-16).
            assert_eq!(raw_seg(&document, paragraph), *expected, "paragraph {paragraph}");
        }
        assert_eq!([stored[15].3, stored[16].3, stored[17].3], [1144, 1656, 1860]);
    }

    const RATIOS: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-ratios.hwpx");
    const MIXED: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-mixed.hwpx");
    const MIXED2: &[u8] = include_bytes!("../../tests/fixtures/hangul-ruby-mixed2.hwpx");

    /// Lays `paragraphs` out again by typing a character at their start and taking it back.
    fn lay_out_again(document: &mut crate::Document, paragraphs: impl IntoIterator<Item = usize>) {
        for paragraph in paragraphs {
            let core = &mut document.inner.core;
            core.insert_text_native(0, paragraph, 0, "x").unwrap_or_else(|error| panic!("paragraph {paragraph}: {error:?}"));
            core.delete_text_native(0, paragraph, 0, 1).unwrap_or_else(|error| panic!("paragraph {paragraph}: {error:?}"));
        }
    }

    /// The baseline of a line with a 덧말 over its 본말 (12-16, a private Hangul COM instance,
    /// fixture `hangul-ruby-ratios.hwpx`: 漢字 with 한자 over it at 10, 20, 25, 30, 40, 45, 55, 60,
    /// 70, 75, 80, 90, 100, 110, 120, 150 and 200 % of 10pt in paragraphs 1–17, then at 30, 70 and
    /// 100 % of 9, 11 and 13pt). The text height is 본말 + 덧말 cut to a multiple of 4, and the
    /// baseline is a whole percentage of it: (0.85 × 본말 + 덧말) ÷ (본말 + 덧말) rounded to a
    /// percent, halves up (20 % is 87.5 → 88, 100 % is 92.5 → 93). Laid out again, Jueony's lines
    /// are Hangul's.
    #[test]
    fn a_ruby_over_its_main_text_puts_the_baseline_where_hangul_does() {
        let hangul = open_document(RATIOS).unwrap();
        let stored: Vec<_> = (1..=25).map(|paragraph| raw_seg(&hangul, paragraph)).collect();
        let values = |index: usize| (stored[index].1, stored[index].2, stored[index].3, stored[index].4);
        // vertsize, textheight, baseline, spacing.
        assert_eq!(values(0), (1000, 1100, 946, 660));
        assert_eq!(values(1), (1000, 1200, 1056, 720));
        assert_eq!(values(2), (1000, 1248, 1098, 748));
        assert_eq!(values(5), (1000, 1448, 1303, 868));
        assert_eq!(values(9), (1000, 1748, 1591, 1048));
        assert_eq!(values(12), (1000, 2000, 1860, 1200));
        assert_eq!(values(16), (1000, 3000, 2850, 1800));
        assert_eq!(values(17), (900, 1168, 1028, 700));
        assert_eq!(values(21), (1100, 1868, 1700, 1120));
        assert_eq!(values(24), (1300, 2208, 2009, 1324));
        let mut document = open_document(RATIOS).unwrap();
        lay_out_again(&mut document, 1..=25);
        for (index, expected) in stored.iter().enumerate() {
            assert_eq!(raw_seg(&document, index + 1), *expected, "paragraph {}", index + 1);
        }
    }

    /// A 덧말 line that also holds text of another size (12-16, fixtures `hangul-ruby-mixed*.hwpx`):
    /// the text height is the tallest of the characters and the 덧말 boxes, the baseline the
    /// lowest of their baselines, each chosen on its own, and `vertsize` is the text height once
    /// the line's character sizes differ.
    #[test]
    fn a_ruby_line_with_other_sizes_takes_the_tallest_box_and_the_lowest_baseline() {
        let values = |document: &crate::Document, paragraph: usize| {
            let seg = raw_seg(document, paragraph);
            (seg.1, seg.2, seg.3, seg.4)
        };
        // Paragraphs 1–7: 10pt 본말 with the 덧말 over it and 12, 14 and 16pt text after it; over
        // it at 100 % with 14pt text; at 30 % with 12pt text; under it at 30 % with 14pt text; two
        // 덧말 over at 30 and 100 %.
        let expected = [
            (1500, 1500, 1350, 900), (1500, 1500, 1350, 900), (1600, 1600, 1360, 960), (2000, 2000, 1860, 1200),
            (1300, 1300, 1144, 780), (1400, 1400, 1190, 840), (1000, 2000, 1860, 1200),
        ];
        let hangul = open_document(MIXED).unwrap();
        let stored: Vec<_> = (1..=7).map(|paragraph| raw_seg(&hangul, paragraph)).collect();
        assert_eq!((1..=7).map(|paragraph| values(&hangul, paragraph)).collect::<Vec<_>>(), expected);
        let mut document = open_document(MIXED).unwrap();
        lay_out_again(&mut document, 1..=7);
        assert_eq!((1..=7).map(|paragraph| raw_seg(&document, paragraph)).collect::<Vec<_>>(), stored);
        // The first paragraph's 20pt 덧말 line starts with the section's 10pt controls; then 12pt
        // text before a 10pt 덧말, 8pt text after and before one, and 12pt text after and before a
        // 덧말 under its 본말 (1408 tall on the 12pt baseline).
        let expected = [
            (0, (3000, 3000, 2700, 1800)), (5, (1500, 1500, 1350, 900)), (6, (1500, 1500, 1350, 900)),
            (7, (1500, 1500, 1350, 900)), (8, (1408, 1408, 1020, 844)), (9, (1408, 1408, 1020, 844)),
        ];
        let hangul = open_document(MIXED2).unwrap();
        let mut document = open_document(MIXED2).unwrap();
        lay_out_again(&mut document, expected.iter().map(|(paragraph, _)| *paragraph));
        for (paragraph, seg) in expected {
            assert_eq!(values(&hangul, paragraph), seg, "Hangul's paragraph {paragraph}");
            assert_eq!(values(&document, paragraph), seg, "paragraph {paragraph} laid out again");
        }
    }

    /// Jueony's own 덧말 lines are saved as Hangul saves them: `vertsize` 1000 with text height
    /// 1500 over the 본말, 1408 under it, and the line after starts 1500 + 900 further down.
    #[test]
    fn an_inserted_rubys_line_is_saved_with_hanguls_values() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = body(0);
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte: "앞뒤".len() } }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(1), bytes: 0..0 }, replacement: "다음" }).unwrap();
        document.apply(DocumentEdit::InsertRuby { range: TextRange { paragraph, bytes: 3..3 }, main: "漢字", ruby: "한자", below: false, style: 0 }).unwrap();
        assert_eq!(raw_seg(&document, 0), (0, 1000, 1500, 1350, 900));
        assert_eq!(raw_seg(&document, 1).0, 1500 + 900);
        let saved = document.encode(DocumentFormat::Hwpx).unwrap();
        let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&saved).unwrap().read_file("Contents/section0.xml").unwrap();
        assert!(section.contains(r#"vertpos="0" vertsize="1000" textheight="1500" baseline="1350" spacing="900""#), "{section}");
        assert!(section.contains(r#"vertpos="2400" vertsize="1000" textheight="1000" baseline="850" spacing="600""#), "{section}");
        let reopened = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!((raw_seg(&reopened, 0), raw_seg(&reopened, 1).0), ((0, 1000, 1500, 1350, 900), 2400));
        // The 본말 is still drawn on the grown baseline and the next line under the grown line.
        let runs = page_runs(&document);
        let (main, next) = (find(&runs, "漢字", 0), find(&runs, "다음", 0));
        near(next.2 - main.2, (2400.0 + 850.0 - 1350.0) / 75.0, 0.05, "다음 under the 덧말 line");
        // Under it: 1408 and the next line 1408 + 844 down.
        document.apply(DocumentEdit::EditRuby { at: TextPosition { paragraph, byte: 3 }, main: "漢字", ruby: "한자", below: true, style: 0 }).unwrap();
        assert_eq!(raw_seg(&document, 0), (0, 1000, 1408, 850, 844));
        assert_eq!(raw_seg(&document, 1).0, 1408 + 844);
    }

    /// Hangul 2024 narrows a 덧말 wider than its 본말 with 장평, not 자간 (12-14 page images,
    /// fixture `hangul-ruby.*`): the glyphs are squeezed to the 본말's width.
    #[test]
    fn a_wide_ruby_is_squeezed_with_its_width_ratio() {
        fn styled(node: &RenderNode, out: &mut Vec<(String, f64, f64, f64)>) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                out.push((run.text.clone(), run.style.ratio, run.style.letter_spacing, node.bbox.width));
            }
            for child in &node.children {
                styled(child, out);
            }
        }
        for bytes in [HWP, HWPX] {
            let document = open_document(bytes).unwrap();
            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let mut runs = Vec::new();
            styled(&tree.root, &mut runs);
            let get = |text: &str| runs.iter().find(|run| run.0 == text).unwrap_or_else(|| panic!("{text} in {runs:#?}")).clone();
            let size = 1000.0 / 75.0;
            // 가나다 over 가: 장평 2/3, 자간 untouched, as wide as 가.
            let squeezed = get("가나다");
            near(squeezed.1, 2.0 / 3.0, 0.01, "가나다 장평");
            near(squeezed.2, 0.0, 1e-9, "가나다 자간");
            near(squeezed.3, size, 0.6, "가나다 width (the engine rounds small glyphs)");
            // 가나다라마바사 over 가나: 2 / 3.5 of its width.
            let long = get("가나다라마바사");
            near(long.1, 2.0 / 3.5, 0.01, "가나다라마바사 장평");
            near(long.3, 2.0 * size, 1.0, "가나다라마바사 width");
            // A 덧말 that fits keeps 100 %.
            near(get("가나").1, 1.0, 1e-9, "가나 장평");
            // The page the window draws carries the 장평 with the run.
            let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            let run = page.text.iter().find(|run| run.text == "가나다").expect("가나다 run");
            near(run.width_ratio, 2.0 / 3.0, 0.01, "page run 장평");
            assert!(page.text.iter().filter(|run| run.text == "앞").all(|run| (run.width_ratio - 1.0).abs() < 1e-9));
        }
    }

    /// 12-15: the cell caret keeps a side of a 덧말 like the body caret: both sides are drawn at
    /// the 본말 box's edges, typing where the 덧말 sits goes after it (Hangul leaves the caret
    /// after a 덧말 it puts in) and typing on its front side goes before it.
    #[test]
    fn the_cell_caret_has_both_sides_of_a_ruby() {
        let mut document = open_document(STYLE_HWPX).unwrap();
        let cell = fixture_cell(&document, 1, 0);
        let at = |byte| crate::CellTextPosition { paragraph: cell, byte };
        let range = |bytes| crate::CellTextRange { paragraph: cell, bytes };
        let rubies = |document: &crate::Document| document.cell_rubies(cell).iter().map(|ruby| ruby.at.byte).collect::<Vec<_>>();
        document.replace_cell_text(range(0..0), "앞뒤").unwrap();
        document.insert_cell_ruby(range(3..3), "漢字", "한자", false, 0).unwrap();
        let (before, after) = document.cell_ruby_caret_sides(at(3)).expect("both sides");
        let caret = document.cell_caret_rect(at(3)).unwrap();
        assert!(after.x > before.x + 20.0, "{before:?} {after:?}");
        assert!((caret.x - before.x).abs() < 0.2 || (caret.x - after.x).abs() < 0.2, "{caret:?} {before:?} {after:?}");
        assert_eq!((before.y, before.height), (caret.y, caret.height));
        assert_eq!(document.cell_ruby_caret_sides(at(0)), None);
        // After it: typing goes after the 덧말.
        let typed = document.replace_cell_text(range(3..3), "X").unwrap();
        assert_eq!((document.cell_paragraph_text(cell).unwrap(), rubies(&document), typed.caret), ("앞X뒤".into(), vec![3], at(4)));
        // Before it: typing goes in front of it and the caret stays before it.
        assert!(document.type_before_cell_ruby(at(0), "Y").is_err());
        assert!(document.type_before_cell_ruby(at(3), "").is_err());
        assert_eq!(document.type_before_cell_ruby(at(3), "Y").unwrap(), at(4));
        assert_eq!((document.cell_paragraph_text(cell).unwrap(), rubies(&document)), ("앞YX뒤".into(), vec![4]));
        // A block ending at it is typed over before it.
        document.replace_cell_text(range(0..4), "Q").unwrap();
        assert_eq!((document.cell_paragraph_text(cell).unwrap(), rubies(&document)), ("QX뒤".into(), vec![1]));
        assert_eq!(document.cell_rubies(cell)[0].main, "漢字");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!((reopened.cell_paragraph_text(cell).unwrap(), rubies(&reopened)), ("QX뒤".into(), vec![1]), "{format:?}");
        }
    }
}
