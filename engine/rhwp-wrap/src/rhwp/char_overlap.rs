//! 글자 겹치기 (Hangul's 입력 > 입력 도우미 > 글자 겹치기): 넣기, 지우기, where the caret goes
//! around one, and what the page shows for it.
//!
//! Hangul 2024 (12-15, a private COM instance running `ComposeChars` with its `ChCompose`
//! parameter set, fixture `hangul-char-overlap.*`): the letters live only in the control
//! (`tcps` / `hp:compose`) and the paragraph text keeps an eight-unit slot for it. 겹치기 종류
//! is stored as 0 … 13 in the dialog's order (HWPX `CHAR`, `SHAPE_CIRCLE` … `SHAPE_LIGHT`,
//! `SHAPE_RHOMBUS`, `SHAPE_REVERSAL_RHOMBUS`, `SHAPE_ROUNDED_RECTANGLE` and the three
//! `SHAPE_…_CIRCULATE_TRIANGLE`), 글자 크기 조절 as `charSz` in steps of 10 % (the dialog's
//! 50 % … 150 % list is −8 … 2, its 100 % is −3) and 모양 안에 글자 겹치기 as `composeType`
//! `OVERLAP` instead of `SPREAD`. The control lists ten 글자 모양 slots: the caret's first, the
//! rest unset. The engine draws it (`renderer::char_overlap_shapes`).

use ::rhwp::model::control::{CharOverlap, Control};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::renderer::char_overlap_shapes::{char_overlap_run_drawing, LAST_OVERLAP_SHAPE};
use ::rhwp::renderer::composer::CharOverlapInfo;
use ::rhwp::renderer::render_tree::{RenderNode, TextRunNode};

use super::{body_paragraph, typable_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, BodyUnderline, EditDocumentError, Page, PageSimpleShape, PageTextRun, Rect, TextPosition, TextRange};

/// 글자 겹치기 takes up to nine letters.
const MAX_LETTERS: usize = 9;
/// The 글자 모양 slots Hangul writes for a 글자 겹치기.
const SHAPE_SLOTS: usize = 10;

/// Letters and a shape the dialog may store: one to nine letters with no blank (Hangul's help:
/// 공백 문자는 사용할 수 없습니다) and a shape Hangul has.
pub(super) fn valid_overlap(chars: &str, shape: u8) -> bool {
    let count = chars.chars().count();
    (1..=MAX_LETTERS).contains(&count) && !chars.chars().any(|ch| ch.is_control() || ch.is_whitespace())
        && shape <= LAST_OVERLAP_SHAPE
}

/// The text scalars of each 글자 겹치기 in `paragraph`, with its control index.
fn overlap_scalars(paragraph: &Paragraph) -> Vec<(usize, usize)> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter(|(_, (control, _))| matches!(control, Control::CharOverlap(_)))
        .map(|(index, (_, position))| (index, position))
        .collect()
}

/// How many 글자 겹치기 sit at or before text scalar `scalar`: each takes one caret position of
/// the core's, and the caret at an overlap's own scalar is after it.
pub(super) fn overlaps_through(paragraph: &Paragraph, scalar: usize) -> usize {
    overlap_scalars(paragraph).into_iter().filter(|&(_, position)| position <= scalar).count()
}

/// The text scalar for the core's caret position `offset`, which counts each 글자 겹치기 as one.
pub(super) fn text_scalar(paragraph: &Paragraph, offset: usize) -> usize {
    let mut overlaps: Vec<usize> = overlap_scalars(paragraph).into_iter().map(|(_, position)| position).collect();
    if overlaps.is_empty() {
        return offset;
    }
    overlaps.sort_unstable();
    let (mut scalar, mut walked, mut next) = (0, 0, 0);
    while walked < offset {
        if overlaps.get(next) == Some(&scalar) {
            next += 1;
        } else {
            scalar += 1;
        }
        walked += 1;
    }
    scalar
}

/// What the page shows for the 글자 겹치기 run `run` at `node`: its shape as marks under the
/// text and each letter as a run of its own, placed as Hangul places them.
pub(super) fn collect_page_items(node: &RenderNode, run: &TextRunNode, overlap: &CharOverlapInfo, page: &mut Page) {
    let drawing = char_overlap_run_drawing(&run.text, &run.style, overlap, node.bbox.x, node.bbox.width, node.bbox.y + run.baseline);
    let ink = super::page_background::rgb(run.style.color);
    for outline in &drawing.outlines {
        page.simple_shapes.push(PageSimpleShape::Mark {
            points: outline.points(),
            fill: outline.filled.then_some(ink),
            stroke: (!outline.filled).then_some((ink, outline.stroke_width)),
        });
        page.simple_shape_owners.push(None);
    }
    // 해·재활용 are a symbol font's glyph in the text colour, under the letters (-zza).
    if let Some(symbol) = &drawing.symbol {
        // The run starts at the glyph's origin; it reaches the ink's right edge.
        let (ink_x, _, ink_width, _) = symbol.ink;
        page.text.push(PageTextRun {
            text: symbol.text.clone(),
            bounds: Rect {
                x: symbol.x, y: symbol.baseline - 0.85 * symbol.font_size,
                width: (ink_x + ink_width - symbol.x).max(0.0), height: symbol.font_size,
            },
            baseline_y: symbol.baseline,
            font_family: symbol.font_family.clone(),
            font_size: symbol.font_size,
            font_weight: crate::FontWeight::Regular,
            font_slant: crate::FontSlant::Upright,
            underline: BodyUnderline::Off,
            color: ink,
            highlight: None,
            letter_spacing: 0.0,
            width_ratio: 1.0,
            effects: Default::default(),
        });
    }
    let format = super::character_format_from_flags(run.style.bold, run.style.italic);
    for letter in &drawing.letters {
        page.text.push(PageTextRun {
            text: letter.text.clone(),
            bounds: Rect { x: letter.x, y: letter.baseline - 0.85 * letter.font_size, width: letter.advance * letter.ratio, height: letter.font_size },
            baseline_y: letter.baseline,
            font_family: run.style.font_family.clone(),
            font_size: letter.font_size,
            font_weight: format.weight,
            font_slant: format.slant,
            underline: BodyUnderline::Off,
            color: if drawing.white_letters { [255, 255, 255] } else { ink },
            highlight: None,
            letter_spacing: 0.0,
            width_ratio: letter.ratio,
            effects: Default::default(),
        });
    }
}

impl EngineDocument {
    /// How many 글자 겹치기 sit right where `range` starts.
    pub(super) fn char_overlaps_before(&self, range: &TextRange) -> usize {
        let Some(paragraph) = body_paragraph(&self.core, range.paragraph) else { return 0 };
        let Some(start) = paragraph.text.get(..range.bytes.start).map(|prefix| prefix.chars().count()) else { return 0 };
        overlap_scalars(paragraph).into_iter().filter(|&(_, position)| position == start).count()
    }

    /// A text replacement at a 글자 겹치기's position: the caret there is after the control, so
    /// the control stays in front of the new text (at a paragraph's end the core would leave it
    /// behind the text). One edit.
    pub(super) fn replace_text_after_overlaps(&mut self, range: TextRange, replacement: &str, given: Option<u32>) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::EditFailed;
        let target = range.paragraph;
        let held = self.char_overlaps_before(&range);
        let start = body_paragraph(&self.core, target).and_then(|paragraph| paragraph.text.get(..range.bytes.start))
            .map(|prefix| prefix.chars().count()).ok_or(EditDocumentError::InvalidRange)?;
        let links = super::control_codes::field_ids(&self.core, target);
        let snapshot = given.unwrap_or_else(|| {
            self.prune_checkpoints();
            self.core.save_snapshot_native()
        });
        let result = self.replace_plain_text_with_rollback(range, replacement, Some(snapshot)).and_then(|edit| {
            Self::apply_with_rollback(&mut self.core, snapshot, |core| {
                for _ in 0..held {
                    let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
                    let placed = overlap_scalars(paragraph);
                    if placed.iter().filter(|&&(_, position)| position == start).count() >= held {
                        break;
                    }
                    // The first one carried behind the new text goes back in front of it.
                    let &(index, _) = placed.iter().find(|&&(_, position)| position > start).ok_or(EditFailed)?;
                    let Some(Control::CharOverlap(control)) = paragraph.controls.get(index).cloned() else { return Err(EditFailed) };
                    core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditFailed)?;
                    core.insert_char_overlap_native(target.section, target.paragraph, start, control).map_err(|_| EditFailed)?;
                }
                super::control_codes::repoint_field_ranges(core, target, &links)?;
                let kept = body_paragraph(core, target).map(overlap_scalars).unwrap_or_default();
                (kept.iter().filter(|&&(_, position)| position == start).count() >= held).then_some(edit).ok_or(EditFailed)
            })
        });
        if given.is_none() {
            self.core.discard_snapshot_native(snapshot);
        }
        result
    }

    /// Typing with the caret on the front side of the 글자 겹치기 at `at` (Hangul 2024, 12-16: X
    /// typed there in 앞⑫뒤 gives 앞X⑫뒤 and the caret stays in front of it). The text is typed
    /// as at any caret, which puts it after the controls there, and they then move after it, as
    /// one edit.
    pub(crate) fn type_before_char_overlap(&mut self, at: TextPosition, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let range = TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte };
        let held = self.char_overlaps_before(&range);
        if held == 0 || text.is_empty() {
            return Err(InvalidRange);
        }
        let target = at.paragraph;
        let start = body_paragraph(&self.core, target).and_then(|paragraph| paragraph.text.get(..at.byte))
            .map(|prefix| prefix.chars().count()).ok_or(InvalidRange)?;
        let end = start + text.chars().count();
        let links = super::control_codes::field_ids(&self.core, target);
        self.prune_checkpoints();
        let snapshot = self.core.save_snapshot_native();
        let result = self.replace_text_with_rollback(range, text, Some(snapshot)).and_then(|edit| {
            Self::apply_with_rollback(&mut self.core, snapshot, |core| {
                for _ in 0..held {
                    let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
                    let Some(&(index, _)) = overlap_scalars(paragraph).iter().find(|&&(_, position)| position == start) else { break };
                    let Some(Control::CharOverlap(control)) = paragraph.controls.get(index).cloned() else { return Err(EditFailed) };
                    core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditFailed)?;
                    core.insert_char_overlap_native(target.section, target.paragraph, end, control).map_err(|_| EditFailed)?;
                }
                super::control_codes::repoint_field_ranges(core, target, &links)?;
                let moved = body_paragraph(core, target).map(overlap_scalars).unwrap_or_default();
                (moved.iter().filter(|&&(_, position)| position == end).count() >= held).then_some(edit).ok_or(EditFailed)
            })
        });
        self.core.discard_snapshot_native(snapshot);
        result
    }

    /// Where the caret is drawn on each side of a 글자 겹치기 drawn right before `caret` (which the
    /// engine draws after it): the left and right edges of its box on the caret's line. In a cell
    /// of a table inside a table cell the engine draws the caret at a 글자 겹치기's position in
    /// front of it instead; with none ending at `caret`, one starting there is taken.
    pub(crate) fn char_overlap_caret_sides(&self, caret: crate::CaretRect) -> Option<(crate::CaretRect, crate::CaretRect)> {
        use ::rhwp::renderer::render_tree::RenderNodeType;

        /// The nearest overlap box ending (`[0]`) and starting (`[1]`) at the caret.
        fn find(node: &RenderNode, caret: &crate::CaretRect, best: &mut [Option<(f64, f64, f64)>; 2]) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                let (top, bottom) = (node.bbox.y, node.bbox.y + node.bbox.height);
                let (left, right) = (node.bbox.x, node.bbox.x + node.bbox.width);
                if run.char_overlap.is_some() && bottom >= caret.y && top <= caret.y + caret.height {
                    for (slot, edge) in best.iter_mut().zip([right, left]) {
                        let distance = (edge - caret.x).abs();
                        if distance <= 1.5 && slot.is_none_or(|(_, _, nearest)| distance < nearest) {
                            *slot = Some((left, right, distance));
                        }
                    }
                }
            }
            for child in &node.children {
                find(child, caret, best);
            }
        }

        let tree = self.core.build_page_render_tree(caret.page_index).ok()?;
        let mut best = [None, None];
        find(&tree.root, &caret, &mut best);
        match best {
            [Some((left, _, _)), _] => Some((crate::CaretRect { x: left, ..caret }, caret)),
            [None, Some((_, right, _))] => Some((caret, crate::CaretRect { x: right, ..caret })),
            [None, None] => None,
        }
    }

    pub(crate) fn body_char_overlaps(&self, target: BodyParagraph) -> Vec<TextPosition> {
        let Some(paragraph) = body_paragraph(&self.core, target) else { return Vec::new() };
        let byte = |scalar: usize| paragraph.text.char_indices().nth(scalar).map_or(paragraph.text.len(), |(byte, _)| byte);
        overlap_scalars(paragraph).into_iter().map(|(_, position)| TextPosition { paragraph: target, byte: byte(position) }).collect()
    }

    pub(crate) fn insert_char_overlap(&mut self, range: TextRange, chars: &str, shape: u8, size: i8, inside: bool) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if !valid_overlap(chars, shape) || range.bytes.start > range.bytes.end {
            return Err(InvalidRange);
        }
        let target = range.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &range.bytes)?;
        let start = paragraph.text.get(..range.bytes.start).ok_or(InvalidRange)?.chars().count();
        let count = paragraph.text.get(range.bytes.clone()).ok_or(InvalidRange)?.chars().count();
        let mut char_shape_ids = vec![u32::MAX; SHAPE_SLOTS];
        char_shape_ids[0] = paragraph.char_shape_id_at(start).unwrap_or(0);
        let control = CharOverlap {
            chars: chars.chars().collect(), border_type: shape, inner_char_size: size, expansion: u8::from(inside), char_shape_ids,
        };
        let before = overlap_scalars(paragraph).len();
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            if count > 0 {
                core.delete_text_native(target.section, target.paragraph, start, count).map_err(|_| EditFailed)?;
            }
            core.insert_char_overlap_native(target.section, target.paragraph, start, control).map_err(|_| EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            let placed = body_paragraph(core, target).map(overlap_scalars).unwrap_or_default();
            (placed.len() == before + 1 && placed.iter().any(|&(_, position)| position == start)).then_some(()).ok_or(EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: Some(TextPosition { paragraph: target, byte: range.bytes.start }) })
    }

    pub(crate) fn delete_char_overlap(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound};
        let target = at.paragraph;
        let paragraph = body_paragraph(&self.core, target).ok_or(ParagraphNotFound)?;
        typable_paragraph(&self.core, target, &(at.byte..at.byte))?;
        let scalar = paragraph.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let overlaps = overlap_scalars(paragraph);
        // The caret is after every 글자 겹치기 at its position, so the last one goes.
        let index = overlaps.iter().rev().find(|&&(_, position)| position == scalar).map(|&(index, _)| index).ok_or(InvalidRange)?;
        let text = paragraph.text.clone();
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            let kept = body_paragraph(core, target).is_some_and(|paragraph| paragraph.text == text && overlap_scalars(paragraph).len() + 1 == overlaps.len());
            kept.then_some(()).ok_or(EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: Some(at) })
    }
}

#[cfg(test)]
mod tests {
    use crate::{open_document, BodyParagraph, DocumentEdit, DocumentFormat, ModifyData, PageRange, PageSimpleShape, TextPosition, TextRange};

    /// Hangul 2024 saved these (12-15): paragraph 0 holds the fourteen kinds around "12", 1 the
    /// same with 모양 안에 글자 겹치기, 2 around "가", 3 a circle with 글자 크기 조절 −50 … 50,
    /// 4 and 5 around "가나다" (side by side, then stacked).
    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-char-overlap.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-char-overlap.hwpx");

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    fn overlaps(document: &crate::Document, paragraph: usize) -> Vec<ModifyData> {
        let controls = document.inner.core.document().sections[0].paragraphs[paragraph].controls.len();
        (0..controls).filter_map(|control| document.modify_data(body(paragraph), control))
            .filter(|data| matches!(data, ModifyData::CharOverlap { .. })).collect()
    }

    fn overlap(chars: &str, shape: u8, size: i8, inside: bool) -> ModifyData {
        ModifyData::CharOverlap { chars: chars.into(), shape, size, inside }
    }

    #[test]
    fn overlap_reads_every_kind_size_and_way_hangul_saved() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let document = open_document(bytes).unwrap();
            let kinds = |chars: &str, inside: bool| (0..=13).map(|shape| overlap(chars, shape, -3, inside)).collect::<Vec<_>>();
            assert_eq!(overlaps(&document, 0), kinds("12", false), "{label}");
            assert_eq!(overlaps(&document, 1), kinds("12", true), "{label}");
            assert_eq!(overlaps(&document, 2), kinds("가", false), "{label}");
            let sizes: Vec<ModifyData> = [-50, -20, -10, -3, 0, 10, 20, 50].into_iter().map(|size| overlap("12", 1, size, false))
                .chain([-50, -20, 0, 20, 50].into_iter().map(|size| overlap("12", 1, size, true))).collect();
            assert_eq!(overlaps(&document, 3), sizes, "{label}");
            assert_eq!(overlaps(&document, 4), kinds("가나다", false), "{label}");
            assert_eq!(overlaps(&document, 5), kinds("가나다", true), "{label}");
            // Saving again keeps every one, in both formats.
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?}: {error:?}"))).unwrap();
                for paragraph in 0..6 {
                    assert_eq!(overlaps(&reopened, paragraph), overlaps(&document, paragraph), "{label} → {format:?} {paragraph}");
                }
            }
        }
    }

    #[test]
    fn overlap_page_shows_the_shape_under_its_letters() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let document = open_document(bytes).unwrap();
            let layout = document.layout(PageRange(0..1)).unwrap();
            let page = &layout.pages[0];
            let marks: Vec<_> = page.simple_shapes.iter().zip(&page.simple_shape_owners).filter_map(|(shape, owner)| match shape {
                PageSimpleShape::Mark { points, fill, stroke } => {
                    assert!(owner.is_none() && points.len() >= 3 && (fill.is_some() != stroke.is_some()), "{label}");
                    Some(fill.is_some())
                }
                _ => None,
            }).collect();
            // Each row of fourteen kinds has nine single outlines; 해 and the three 재활용 are a
            // symbol font's glyphs instead (-zza), in the text colour.
            assert!(marks.len() >= 5 * 9, "{label}: {}", marks.len());
            for symbol in ["\u{263C}", "\u{2672}", "\u{267A}", "\u{267B}"] {
                let glyphs: Vec<_> = page.text.iter().filter(|run| run.text == symbol).collect();
                assert!(glyphs.len() >= 5 && glyphs.iter().all(|run| run.font_family == "Segoe UI Symbol" && run.color != [255, 255, 255]),
                    "{label}: {symbol} {}", glyphs.len());
            }
            assert!(marks.iter().any(|filled| *filled) && marks.iter().any(|filled| !*filled), "{label}");
            // Reversed shapes write their letters in white.
            assert!(page.text.iter().any(|run| run.color == [255, 255, 255] && run.text == "가"), "{label}");
            // Side by side letters are narrowed; stacked ones are not.
            assert!(page.text.iter().any(|run| run.text == "나" && run.width_ratio < 0.5), "{label}");
            assert!(page.text.iter().any(|run| run.text == "나" && run.width_ratio == 1.0), "{label}");
            let svg = document.inner.core.render_page_svg_native(0).unwrap();
            let (polygons, symbols) = (svg.matches("<polygon").count(), svg.matches("font-family=\"Segoe UI Symbol\"").count());
            assert!(polygons >= 10 && symbols >= 5 * 4, "{label}: {polygons} polygons, {symbols} symbols");
        }
    }

    #[test]
    fn overlap_goes_in_at_the_caret_and_is_typed_around_and_removed() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "앞글뒤" }).unwrap();
            let at = "앞".len();
            // The selected 글 becomes the 글자 겹치기.
            let edit = document.insert_char_overlap(TextRange { paragraph: body(0), bytes: at..at + "글".len() }, "가나", 7, 2, true).unwrap();
            assert_eq!(edit.insertion_end, Some(TextPosition { paragraph: body(0), byte: at }));
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞뒤");
            assert_eq!(overlaps(&document, 0), vec![overlap("가나", 7, 2, true)]);
            assert_eq!(document.body_char_overlaps(body(0)), vec![TextPosition { paragraph: body(0), byte: at }]);
            // The caret there is after the control: one letter box right of the caret before 앞's end.
            let caret = |document: &crate::Document, byte: usize| document.caret_rect(TextPosition { paragraph: body(0), byte }).unwrap().x;
            assert!(caret(&document, at) > caret(&document, 0) + 15.0, "{format:?}: {} {}", caret(&document, at), caret(&document, 0));
            assert!(caret(&document, "앞뒤".len()) > caret(&document, at) + 5.0, "{format:?}");
            // Typing there goes after it, and it stays through a save.
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: at..at }, replacement: "x" }).unwrap();
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞x뒤");
            assert_eq!(document.body_char_overlaps(body(0)), vec![TextPosition { paragraph: body(0), byte: at }]);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "앞x뒤", "{format:?}");
            assert_eq!(overlaps(&reopened, 0), vec![overlap("가나", 7, 2, true)], "{format:?}");
            assert_eq!(reopened.body_char_overlaps(body(0)), vec![TextPosition { paragraph: body(0), byte: at }], "{format:?}");
            // At the paragraph's end too, text typed after the control stays after it.
            let end = document.paragraph_text(body(0)).unwrap().len();
            document.insert_char_overlap(TextRange { paragraph: body(0), bytes: end..end }, "1", 1, -3, false).unwrap();
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: end..end }, replacement: "끝" }).unwrap();
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞x뒤끝");
            assert_eq!(document.body_char_overlaps(body(0)), vec![TextPosition { paragraph: body(0), byte: at }, TextPosition { paragraph: body(0), byte: end }], "{format:?}");
            document.delete_char_overlap(TextPosition { paragraph: body(0), byte: end }).unwrap();
            // What cannot be stored is refused and changes nothing.
            for (chars, shape) in [("", 1), ("가 나", 1), ("1234567890", 1), ("가", 14)] {
                assert!(document.insert_char_overlap(TextRange { paragraph: body(0), bytes: 0..0 }, chars, shape, -3, false).is_err(), "{chars:?} {shape}");
            }
            assert!(document.delete_char_overlap(TextPosition { paragraph: body(0), byte: 0 }).is_err());
            // Backspace right after it takes it away and leaves the text.
            document.delete_char_overlap(TextPosition { paragraph: body(0), byte: at }).unwrap();
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞x뒤끝");
            assert!(overlaps(&document, 0).is_empty() && document.body_char_overlaps(body(0)).is_empty());
        }
    }

    /// Hangul 2024 (12-16, 20 pt at 300 dpi): ten circled 12 end where ten 가 do in 함초롬바탕
    /// (0.97 of the letter size), and a 테두리 없음 stacked 1 takes only the width of 1.
    #[test]
    fn overlap_takes_one_full_width_cell_and_has_a_caret_on_each_side() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "가가" }).unwrap();
        let at = "가".len();
        document.insert_char_overlap(TextRange { paragraph: body(0), bytes: at..at }, "12", 1, -3, false).unwrap();
        let caret = |document: &crate::Document, byte: usize| document.caret_rect(TextPosition { paragraph: body(0), byte }).unwrap();
        let letter = caret(&document, "가가".len()).x - caret(&document, at).x;
        let cell = caret(&document, at).x - caret(&document, 0).x - letter;
        assert!(letter > 5.0 && (cell - letter).abs() < 0.5, "cell {cell} letter {letter}");
        // The caret has a side in front of it and one after it.
        let (before, after) = document.char_overlap_caret_sides(caret(&document, at)).unwrap();
        assert_eq!(after, caret(&document, at));
        assert!((after.x - before.x - cell).abs() < 0.5 && (before.x - caret(&document, 0).x - letter).abs() < 0.5);
        assert_eq!(document.char_overlap_caret_sides(caret(&document, 0)), None);
        // A stacked letter with no shape takes its own width.
        let end = "가가".len();
        document.insert_char_overlap(TextRange { paragraph: body(0), bytes: end..end }, "1", 0, -3, true).unwrap();
        let (front, back) = document.char_overlap_caret_sides(caret(&document, end)).unwrap();
        assert!(back.x - front.x > 2.0 && back.x - front.x < letter * 0.7, "{} {letter}", back.x - front.x);
    }

    /// Hangul 2024 (12-16): X typed in front of ⑫ in 앞⑫뒤 gives 앞X⑫뒤 (one undo step).
    #[test]
    fn text_typed_in_front_of_an_overlap_stays_in_front_of_it() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
            let at = TextPosition { paragraph: body(0), byte: "앞".len() };
            assert!(document.type_before_char_overlap(at, "X").is_err(), "no 글자 겹치기 there yet");
            document.insert_char_overlap(TextRange { paragraph: body(0), bytes: at.byte..at.byte }, "12", 1, -3, false).unwrap();
            document.type_before_char_overlap(at, "XY").unwrap();
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞XY뒤");
            let moved = vec![TextPosition { paragraph: body(0), byte: "앞XY".len() }];
            assert_eq!(document.body_char_overlaps(body(0)), moved);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "앞XY뒤", "{format:?}");
            assert_eq!(reopened.body_char_overlaps(body(0)), moved, "{format:?}");
            assert!(document.type_before_char_overlap(at, "").is_err());
        }
    }
}
