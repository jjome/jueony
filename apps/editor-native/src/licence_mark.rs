//! The marks CCL 넣기 and 공공누리 넣기 draw: Jueony's own plain shapes with the conditions written
//! under them. They are not the licences' official logos.

/// What one part of a mark says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Term {
    /// 저작자표시, 출처표시: a head and shoulders.
    Credit,
    /// 비영리, 상업적 이용금지: a coin struck out.
    NonCommercial,
    /// 동일조건변경허락: an arrow that comes round.
    ShareAlike,
    /// 변경금지: a pencil struck out.
    NoChange,
}

/// What 넣기 in either dialog asks for: the text, what to show (0 both, 1 the mark, 2 the text)
/// and the mark's label and conditions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LicenceChoice {
    pub(crate) text: String,
    pub(crate) show: u8,
    pub(crate) label: String,
    pub(crate) terms: Vec<(Term, &'static str)>,
}

impl Term {
    fn drawing(self) -> &'static str {
        match self {
            Self::Credit => "<circle cx=\"20\" cy=\"14\" r=\"5\" fill=\"#333\"/><path d=\"M10 31c0-7 4-11 10-11s10 4 10 11z\" fill=\"#333\"/>",
            Self::NonCommercial => "<circle cx=\"20\" cy=\"20\" r=\"9\" fill=\"none\" stroke=\"#333\" stroke-width=\"2.5\"/><path d=\"M16 17h8M16 23h8M20 13v14\" stroke=\"#333\" stroke-width=\"2\" fill=\"none\"/><path d=\"M9 31L31 9\" stroke=\"#b23a2e\" stroke-width=\"3\"/>",
            Self::ShareAlike => "<path d=\"M28.5 15A10 10 0 1 0 30 21\" fill=\"none\" stroke=\"#333\" stroke-width=\"3\"/><path d=\"M31 9v9h-9z\" fill=\"#333\"/>",
            Self::NoChange => "<path d=\"M12 28l2-6 11-11 4 4-11 11z\" fill=\"none\" stroke=\"#333\" stroke-width=\"2.5\" stroke-linejoin=\"round\"/><path d=\"M9 31L31 9\" stroke=\"#b23a2e\" stroke-width=\"3\"/>",
        }
    }
}

/// The mark as an SVG: `label` in a box, then each condition's drawing with its words under it.
pub(crate) fn svg(label: &str, terms: &[(Term, &str)]) -> String {
    const CELL: usize = 74;
    // The label's box holds its letters: a Hangul letter is as wide as two others.
    let units: usize = label.chars().map(|ch| if ch.is_ascii() { 1 } else { 2 }).sum();
    let head = (units * 8 + 20).max(44);
    let width = head + terms.len() * CELL;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"60\" viewBox=\"0 0 {width} 60\"><rect x=\"1\" y=\"1\" width=\"{}\" height=\"58\" rx=\"6\" fill=\"#fff\" stroke=\"#666\" stroke-width=\"1.5\"/><path d=\"M{head} 1H7a6 6 0 0 0-6 6v46a6 6 0 0 0 6 6h{}z\" fill=\"#4a5a6a\"/><text x=\"{}\" y=\"35\" font-family=\"Malgun Gothic, sans-serif\" font-size=\"15\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#fff\">{}</text>",
        width - 2, head - 7, head / 2, escape(label),
    );
    for (index, (term, words)) in terms.iter().enumerate() {
        let left = head + index * CELL;
        out.push_str(&format!(
            "<g transform=\"translate({} 3)\">{}</g><text x=\"{}\" y=\"52\" font-family=\"Malgun Gothic, sans-serif\" font-size=\"10\" text-anchor=\"middle\" fill=\"#333\">{}</text>",
            left + CELL / 2 - 20, term.drawing(), left + CELL / 2, escape(words),
        ));
    }
    out.push_str("</svg>");
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The terms of a CCL: 저작자표시 always, then the two choices.
pub(crate) fn ccl_terms(commercial: bool, changes: u8) -> Vec<(Term, &'static str)> {
    let mut terms = vec![(Term::Credit, "저작자표시")];
    if !commercial {
        terms.push((Term::NonCommercial, "비영리"));
    }
    match changes {
        1 => terms.push((Term::ShareAlike, "동일조건변경")),
        2 => terms.push((Term::NoChange, "변경금지")),
        _ => {}
    }
    terms
}

/// The terms of a 공공누리 type.
pub(crate) fn kogl_terms(commercial: bool, changes: bool, english: bool) -> Vec<(Term, &'static str)> {
    let say = |korean: &'static str, foreign: &'static str| if english { foreign } else { korean };
    let mut terms = vec![(Term::Credit, say("출처표시", "Attribution"))];
    if !commercial {
        terms.push((Term::NonCommercial, say("상업적 이용금지", "Non-commercial")));
    }
    if !changes {
        terms.push((Term::NoChange, say("변경금지", "No changes")));
    }
    terms
}

/// The mark as a PNG, four times its size on the page, and that size in pixels.
pub(crate) fn png(label: &str, terms: &[(Term, &str)]) -> Option<(Vec<u8>, (u32, u32))> {
    let svg = svg(label, terms);
    let ((width, height), _) = jueony_editor_native::picture_edits::svg_outlines(svg.as_bytes())?;
    let size = (width.round() as u32, height.round() as u32);
    Some((jueony_editor_native::picture_edits::svg_to_png(svg.as_bytes(), size.0 * 4, size.1 * 4)?, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_shows_its_conditions() {
        let terms = ccl_terms(false, 1);
        assert_eq!(terms.iter().map(|(term, _)| *term).collect::<Vec<_>>(), vec![Term::Credit, Term::NonCommercial, Term::ShareAlike]);
        let (png, size) = png("CC BY-NC-SA", &terms).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(size.1, 60);
        assert_eq!(kogl_terms(true, false, true), vec![(Term::Credit, "Attribution"), (Term::NoChange, "No changes")]);
    }
}
