//! What a run of text on a page draws besides its letters in their place: 첨자, 밑줄, 취소선,
//! 강조점, 그림자, 외곽선, 양각 and 음각, and the 각주·미주 번호 in the text. The places and widths are
//! the ones the engine's SVG/PDF writer uses, so the window shows what the preview prints.

use ::rhwp::renderer::layout::{EmbeddedTextMeasurer, TextMeasurer};
use ::rhwp::renderer::render_tree::{FootnoteMarkerNode, RenderNode, RenderNodeType, TextRunNode};
use ::rhwp::model::style::UnderlineType;
use ::rhwp::renderer::{run_effects as engine, SCRIPT_FONT_SCALE, SUBSCRIPT_DROP_EM, SUPERSCRIPT_RISE_EM};

use super::{page_background::rgb, page_rect};
use crate::{BodyUnderline, FontSlant, FontWeight, PageTextRun, RunEffects, RunMark, RunStroke};

/// The blanks a soft-wrapped line ends with, which no line is drawn under or through, as the
/// SVG writer leaves them: the run that holds them and how many there are.
fn wrapped_blanks(line: &RenderNode) -> Option<(u32, usize)> {
    line.children.iter().rev().find_map(|child| {
        let RenderNodeType::TextRun(run) = &child.node_type else { return None };
        run.text.chars().any(|ch| ch != ' ').then(|| {
            let blanks = run.text.chars().rev().take_while(|ch| *ch == ' ').count();
            (child.id, if run.is_para_end || run.is_line_break_end { 0 } else { blanks })
        })
    })
}

thread_local! {
    static WRAPPED_BLANKS: std::cell::Cell<Option<(u32, usize)>> = const { std::cell::Cell::new(None) };
}

/// Called at each text line before its runs.
pub(super) fn enter_line(line: &RenderNode) {
    WRAPPED_BLANKS.set(wrapped_blanks(line));
}

pub(super) fn of_run(node: &RenderNode, run: &TextRunNode, text: &str) -> RunEffects {
    let style = &run.style;
    let base = if style.font_size > 0.0 { style.font_size } else { 12.0 };
    let (size, rise) = if style.superscript {
        (base * SCRIPT_FONT_SCALE, -base * SUPERSCRIPT_RISE_EM)
    } else if style.subscript {
        (base * SCRIPT_FONT_SCALE, base * SUBSCRIPT_DROP_EM)
    } else {
        (base, 0.0)
    };
    let mut effects = RunEffects {
        script: (style.superscript || style.subscript).then_some((size, rise)),
        under: engine::under_passes(style, size).into_iter().map(|(dx, dy, color)| (dx, dy, rgb(color))).collect(),
        shift: engine::letter_shift(style, size),
        outline: engine::outline_pen(style, size),
        lines_underline: style.underline != UnderlineType::None,
        justified: if run.is_vertical { (0.0, 0.0) } else { (style.extra_char_spacing, style.extra_word_spacing) },
        vertical: if !run.is_vertical { 0 } else if run.rotation == 0.0 { 1 } else { 2 },
        ..RunEffects::default()
    };
    let lines = engine::run_lines(style, size);
    let mark = engine::emphasis_mark(style.emphasis_dot);
    if lines.is_empty() && mark.is_none() {
        return effects;
    }
    let count = text.chars().count();
    let positions = EmbeddedTextMeasurer.compute_char_positions(text, style);
    let placed = positions.len() == count + 1;
    let blanks = WRAPPED_BLANKS.get().filter(|(id, _)| *id == node.id).map_or(0, |(_, blanks)| blanks)
        .min(text.chars().rev().take_while(|ch| *ch == ' ').count());
    let to = if blanks > 0 && placed { positions[count - blanks] } else { node.bbox.width };
    effects.lines = lines.into_iter().filter(|_| to > 0.0).map(|line| RunStroke {
        from: 0.0, to, y: rise + line.y, width: line.width, shape: line.shape, color: rgb(line.color),
    }).collect();
    if let (Some(mark), true) = (mark, placed) {
        effects.marks = text.chars().zip(positions.windows(2)).filter(|(ch, _)| !ch.is_whitespace())
            .map(|(_, cell)| RunMark { ch: mark, x: (cell[0] + cell[1]) / 2.0, y: rise - size * 1.05, size: size * 0.3 })
            .collect();
    }
    effects
}

/// A run drawn in pieces (tabs, 글자 격자) keeps its lines and marks whole on the first piece;
/// a run of blanks alone, which leaves no piece, gets one for them.
pub(super) fn keep_whole(mut pieces: Vec<PageTextRun>, whole: &PageTextRun) -> Vec<PageTextRun> {
    if whole.effects.lines.is_empty() && whole.effects.marks.is_empty() {
        return pieces;
    }
    if pieces.is_empty() {
        pieces.push(PageTextRun { text: " ".to_owned(), ..whole.clone() });
    }
    for piece in &mut pieces {
        piece.effects.lines.clear();
        piece.effects.marks.clear();
    }
    let first = &mut pieces[0];
    let dx = whole.bounds.x - first.bounds.x;
    first.effects.lines = whole.effects.lines.iter()
        .map(|line| RunStroke { from: line.from + dx, to: line.to + dx, ..line.clone() }).collect();
    first.effects.marks = whole.effects.marks.iter().map(|mark| RunMark { x: mark.x + dx, ..mark.clone() }).collect();
    pieces
}

/// A 각주·미주 번호 in the text, at the place and size the SVG writer draws it.
pub(super) fn note_mark(node: &RenderNode, marker: &FootnoteMarkerNode) -> PageTextRun {
    PageTextRun {
        text: marker.text.clone(),
        bounds: page_rect(node.bbox),
        baseline_y: node.bbox.y + node.bbox.height * 0.4,
        font_family: marker.font_family.clone(),
        font_size: (marker.base_font_size * 0.55).max(7.0),
        font_weight: FontWeight::Regular,
        font_slant: FontSlant::Upright,
        underline: BodyUnderline::Off,
        color: rgb(marker.color),
        highlight: None,
        letter_spacing: 0.0,
        width_ratio: 1.0,
        effects: RunEffects::default(),
    }
}
