//! 교정 부호 as lines, a rounded box, a ring and wording round the marked text, shared by the
//! page view and 인쇄 so both draw the same marks.

/// One stroke of a 교정 부호, in the coordinates of the box it was made for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ProofShape {
    Line([f32; 2], [f32; 2]),
    /// A box with corners rounded by `unit * 3`.
    Rounded([f32; 4]),
    /// A ring: centre and radius.
    Ring([f32; 2], f32),
    /// Wording written in `[left, top, right, bottom]`.
    Text([f32; 4], String),
}

/// The label of a mark whose label is lengths in page DIPs (the two-part marks and 자리 옮김표),
/// with them `scale` times as long; other labels stay.
pub(crate) fn scaled_label(kind: u8, label: &str, scale: f32) -> String {
    if !matches!(kind, 15..=19) {
        return label.to_owned();
    }
    label.split(',').map(|part| format!("{}", part.parse::<f32>().unwrap_or(0.0) * scale)).collect::<Vec<_>>().join(",")
}

/// The strokes of 교정 부호 `kind` (0 뺌표 … 13 줄 비움표, 14 메모 고침표 … 20 자료 연결) over text in `[left, top, right, bottom]`;
/// `unit` is one screen pixel in these coordinates, so the small parts keep their size.
pub(crate) fn proof_shapes(kind: u8, [left, top, right, bottom]: [f32; 4], label: &str, unit: f32) -> Vec<ProofShape> {
    use ProofShape::{Line, Ring, Rounded, Text};
    let u = |value: f32| value * unit;
    let middle = (top + bottom) / 2.0;
    let line = |from: (f32, f32), to: (f32, f32)| Line([from.0, from.1], [to.0, to.1]);
    let loop_at = |x: f32, y: f32| vec![
        line((x - u(2.0), y), (x + u(3.0), y - u(5.0))),
        line((x + u(3.0), y - u(5.0)), (x + u(6.0), y - u(2.0))),
        line((x + u(6.0), y - u(2.0)), (x + u(2.0), y - u(1.0))),
    ];
    let wording = |from: f32| Text([from, top - u(15.0), from + u(200.0), top], label.to_owned());
    match kind {
        // 뺌표: a rounded box with a small loop at its top right.
        0 => {
            let mut shapes = vec![Rounded([left, top, right, bottom])];
            shapes.extend(loop_at(right, top));
            shapes
        }
        // 고침표: an arch over the text with the new wording above it.
        1 => vec![
            line((left, middle), (left + u(3.0), top)),
            line((left + u(3.0), top), (right - u(3.0), top)),
            line((right - u(3.0), top), (right, middle)),
            Text([left, top - u(15.0), right + u(200.0), top], label.to_owned()),
        ],
        // 지움표: a line through the text ending in a small loop.
        2 => {
            let mut shapes = vec![line((left, middle), (right + u(4.0), middle))];
            shapes.extend(loop_at(right + u(4.0), middle));
            shapes
        }
        // 붙임표: a bow under the text drawing it together.
        3 => vec![
            line((left, bottom - u(3.0)), (left + u(3.0), bottom)),
            line((left + u(3.0), bottom), (right - u(3.0), bottom)),
            line((right - u(3.0), bottom), (right, bottom - u(3.0))),
        ],
        // 줄 붙임표: brackets round the text.
        4 => vec![
            line((left + u(3.0), top), (left, middle)),
            line((left, middle), (left + u(3.0), bottom)),
            line((right - u(3.0), top), (right, middle)),
            line((right, middle), (right - u(3.0), bottom)),
        ],
        // 톱니표: a saw-tooth line under the text.
        5 => {
            let mut shapes = Vec::new();
            let mut x = left;
            let mut up = true;
            while x < right {
                let next = (x + u(3.0)).min(right);
                let (from, to) = if up { (bottom + u(2.0), bottom - u(1.0)) } else { (bottom - u(1.0), bottom + u(2.0)) };
                shapes.push(line((x, from), (next, to)));
                x = next;
                up = !up;
            }
            shapes
        }
        // 생각표: a question mark and a wave above the start.
        6 => vec![Text([left - u(2.0), top - u(14.0), left + u(40.0), top + u(1.0)], "?~".to_owned())],
        // 칭찬표: a small ring under the start of the text.
        7 => vec![Ring([left + u(3.0), bottom + u(2.0)], u(3.0))],
        // 줄표: a straight line under the text.
        8 => vec![line((left, bottom + u(1.0)), (right, bottom + u(1.0)))],
        // 메모 고침표: a box round the text with the wording hung from a line at its right.
        14 => vec![
            Rounded([left, top, right, bottom]),
            line((right, top), (right + u(6.0), top - u(6.0))),
            Text([right + u(6.0), top - u(15.0), right + u(206.0), top], label.to_owned()),
        ],
        // 줄 이음표: from the end of the first line back to the start of the last.
        15 => {
            let height = label.parse::<f32>().unwrap_or(bottom - top).min(bottom - top);
            let (first, last) = (top + height / 2.0, bottom - height / 2.0);
            let turn = (first + last) / 2.0;
            vec![
                line((right - u(4.0), first), (right + u(3.0), first)),
                line((right + u(3.0), first), (right + u(3.0), turn)),
                line((right + u(3.0), turn), (left - u(3.0), turn)),
                line((left - u(3.0), turn), (left - u(3.0), last)),
                line((left - u(3.0), last), (left + u(4.0), last)),
            ]
        }
        // 자리 바꿈표: an S round the two parts, over the first and under the second.
        16 => {
            let split = left + label.parse::<f32>().unwrap_or((right - left) / 2.0);
            vec![
                line((left, bottom), (left, top)),
                line((left, top), (split, top)),
                line((split, top), (split, bottom)),
                line((split, bottom), (right, bottom)),
                line((right, bottom), (right, top)),
            ]
        }
        // 줄 서로 바꿈표: the same on its side, left of the first line and right of the second.
        17 => {
            let split = top + label.parse::<f32>().unwrap_or((bottom - top) / 2.0);
            let split = split.min((top + bottom) / 2.0).max(top);
            vec![
                line((right, top), (left, top)),
                line((left, top), (left, split)),
                line((left, split), (right, split)),
                line((right, split), (right, bottom)),
                line((right, bottom), (left, bottom)),
            ]
        }
        // 자리 옮김표: a bracket at the side the text goes to, and an arrow as long as the move.
        18 | 19 => {
            let mut numbers = label.split(',').map(|part| part.parse::<f32>().unwrap_or(0.0));
            let (from, distance) = (numbers.next().unwrap_or(0.0), numbers.next().unwrap_or(0.0));
            let (start, end) = if kind == 18 { (left + from, left + from + distance) } else { (left + from, left + from - distance) };
            let head = if kind == 18 { -u(4.0) } else { u(4.0) };
            vec![
                line((start, top), (start, bottom)),
                line((start, middle), (end, middle)),
                line((end, middle), (end + head, middle - u(3.0))),
                line((end, middle), (end + head, middle + u(3.0))),
                line((end, top), (end, bottom)),
            ]
        }
        // 자료 연결: a double line under the text and where it leads.
        20 => vec![
            line((left, bottom), (right, bottom)),
            line((left, bottom + u(2.0)), (right, bottom + u(2.0))),
            Text([left, top - u(15.0), right + u(200.0), top], label.to_owned()),
        ],
        // Caret marks, drawn at the caret point.
        _ => {
            let x = (left + right) / 2.0;
            match kind {
                // 띄움표: a V over the gap.
                9 => vec![line((x - u(3.0), top), (x, middle)), line((x, middle), (x + u(3.0), top))],
                // 줄 바꿈표: a hook down from the line and on to the next.
                12 => vec![line((x - u(5.0), top), (x, top)), line((x, top), (x, bottom)), line((x, bottom), (x + u(5.0), bottom))],
                // 줄 비움표: a small cross.
                13 => vec![
                    line((x - u(3.0), middle - u(3.0)), (x + u(3.0), middle + u(3.0))),
                    line((x - u(3.0), middle + u(3.0)), (x + u(3.0), middle - u(3.0))),
                ],
                // 넣음표 (a bow) and 부호 넣음표 (a peak) under the gap, with the wording above.
                _ => {
                    let mut shapes = if kind == 10 {
                        vec![line((x - u(4.0), bottom - u(3.0)), (x, bottom)), line((x, bottom), (x + u(4.0), bottom - u(3.0)))]
                    } else {
                        vec![line((x - u(3.0), bottom), (x, middle)), line((x, middle), (x + u(3.0), bottom))]
                    };
                    shapes.push(wording(x - u(4.0)));
                    shapes
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_has_strokes_and_scales_its_small_parts() {
        let bounds = [10.0, 20.0, 50.0, 30.0];
        for kind in 0..=20 {
            assert!(!proof_shapes(kind, bounds, "고침", 1.0).is_empty(), "kind {kind}");
        }
        assert_eq!(proof_shapes(7, bounds, "", 1.0), vec![ProofShape::Ring([13.0, 32.0], 3.0)]);
        assert_eq!(proof_shapes(7, bounds, "", 2.0), vec![ProofShape::Ring([16.0, 34.0], 6.0)]);
        assert!(matches!(&proof_shapes(1, bounds, "고침", 1.0)[3], ProofShape::Text(_, text) if text == "고침"));
    }
}
