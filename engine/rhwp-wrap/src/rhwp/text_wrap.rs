//! 어울림 (Square text wrap) around floating objects: tests against Hangul 2024 (12-19).

#[cfg(test)]
mod tests {
    use crate::{open_document, Document};
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

    /// Every drawn text run of body paragraphs on `page`: (paragraph, line top, left, right), HWPUNIT
    /// from the page's top left.
    fn drawn_runs(document: &Document, page: u32) -> Vec<(usize, i64, i64, i64)> {
        fn walk(node: &RenderNode, line: Option<(usize, i64)>, out: &mut Vec<(usize, i64, i64, i64)>) {
            let line = match &node.node_type {
                RenderNodeType::TextLine(text_line) => text_line.para_index.map(|para| (para, (node.bbox.y * 75.0).round() as i64)),
                RenderNodeType::Table(_) => return,
                _ => line,
            };
            if let (RenderNodeType::TextRun(run), Some((para, top))) = (&node.node_type, line) {
                if !run.text.trim().is_empty() {
                    out.push((para, top, (node.bbox.x * 75.0).round() as i64, ((node.bbox.x + node.bbox.width) * 75.0).round() as i64));
                }
            }
            for child in &node.children {
                walk(child, line, out);
            }
        }
        let tree = document.inner.core.build_page_render_tree(page).unwrap();
        let mut out = Vec::new();
        walk(&tree.root, None, &mut out);
        out
    }

    /// The boxes of the floating objects drawn on `page` (left, top, right, bottom; HWPUNIT).
    fn object_boxes(document: &Document, page: u32) -> Vec<(i64, i64, i64, i64)> {
        fn walk(node: &RenderNode, out: &mut Vec<(i64, i64, i64, i64)>) {
            if matches!(node.node_type, RenderNodeType::Rectangle(_) | RenderNodeType::Image(_) | RenderNodeType::Table(_)) {
                let b = &node.bbox;
                out.push(((b.x * 75.0).round() as i64, (b.y * 75.0).round() as i64, ((b.x + b.width) * 75.0).round() as i64, ((b.y + b.height) * 75.0).round() as i64));
                return;
            }
            for child in &node.children {
                walk(child, out);
            }
        }
        let tree = document.inner.core.build_page_render_tree(page).unwrap();
        let mut out = Vec::new();
        walk(&tree.root, &mut out);
        out
    }

    /// The pieces of each drawn line: (paragraph, line top) → [(left, right)] merged from the runs.
    fn drawn_pieces(document: &Document, page: u32) -> Vec<(usize, i64, Vec<(i64, i64)>)> {
        let mut lines: std::collections::BTreeMap<(usize, i64), Vec<(i64, i64)>> = std::collections::BTreeMap::new();
        for (para, top, left, right) in drawn_runs(document, page) {
            lines.entry((para, top)).or_default().push((left, right));
        }
        lines
            .into_iter()
            .map(|((para, top), mut runs)| {
                runs.sort();
                let mut pieces: Vec<(i64, i64)> = Vec::new();
                for (left, right) in runs {
                    match pieces.last_mut() {
                        Some(last) if left <= last.1 + 600 => last.1 = last.1.max(right),
                        _ => pieces.push((left, right)),
                    }
                }
                (para, top, pieces)
            })
            .collect()
    }

    #[test]
    #[ignore]
    fn wrap_diagnostics() {
        for (name, bytes) in [("hangul", HANGUL), ("word", WORD), ("gaps-hangul", GAPS_HANGUL), ("gaps-word", GAPS_WORD)] {
            for relaid in [false, true] {
                println!("######## {name} relaid={relaid}");
                let mut document = open_document(bytes).unwrap();
                if relaid {
                    document.inner.core.relayout_for_compatible_document();
                }
                for (index, para) in document.inner.core.document().sections[0].paragraphs.iter().enumerate() {
                    let segs: Vec<String> = para.line_segs.iter().map(|seg| format!("{}@{}:{}+{}", seg.text_start, seg.vertical_pos, seg.column_start, seg.segment_width)).collect();
                    println!("P{index} {}", segs.join(" "));
                }
                for page in 0..document.inner.core.page_count() {
                    println!("== page {page} objects {:?}", object_boxes(&document, page));
                    for (para, top, pieces) in drawn_pieces(&document, page) {
                        println!("  p{para} y={top} {pieces:?}");
                    }
                }
            }
        }
    }

    /// The line pieces of every body paragraph by row: [(column start, width)].
    fn pieces(document: &Document) -> Vec<Vec<Vec<(i32, i32)>>> {
        document.inner.core.document().sections[0].paragraphs.iter()
            .map(|para| {
                let mut rows: Vec<(i32, Vec<(i32, i32)>)> = Vec::new();
                for seg in &para.line_segs {
                    match rows.last_mut() {
                        Some((vpos, row)) if *vpos == seg.vertical_pos => row.push((seg.column_start, seg.segment_width)),
                        _ => rows.push((seg.vertical_pos, vec![(seg.column_start, seg.segment_width)])),
                    }
                }
                rows.into_iter().map(|(_, row)| row).collect()
            })
            .collect()
    }

    #[test]
    fn lines_laid_out_again_wrap_around_objects_as_in_hangul() {
        // 12-19: Hangul 2024 laid out four files with no saved lines (a 한글 문서 and an MS 워드
        // 호환 문서 each) and saved them: on each page an 어울림 rectangle, picture or table 8504
        // square in an anchor paragraph followed by two long paragraphs — left, right, in the
        // middle (both sides), with gaps of 100..8000 on its left, 2300 and 2800 down, with outer
        // margins 1000, in an empty paragraph, 큰 쪽·왼쪽·오른쪽 only, and one on each side.
        // Laid out again, every paragraph gets Hangul's pieces: lines whose box runs into the
        // object's box (with its margins, from its offset) break into the pieces beside it, a
        // piece narrower than 1440 (한글 문서) or 1 mm (MS 워드) taking no text.
        for (name, bytes) in [("hangul", HANGUL), ("word", WORD), ("gaps-hangul", GAPS_HANGUL), ("gaps-word", GAPS_WORD)] {
            let mut document = open_document(bytes).unwrap();
            let hangul = pieces(&document);
            document.inner.core.relayout_for_compatible_document();
            let engine = pieces(&document);
            let mut wrong = Vec::new();
            for (index, (hangul, engine)) in hangul.iter().zip(&engine).enumerate() {
                if hangul != engine {
                    wrong.push(format!("P{index}: hangul {hangul:?} engine {engine:?}"));
                }
            }
            assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
        }
    }

    /// The left edges of the drawn pieces of each line of paragraph `para` (HWPUNIT from the
    /// column's left), row by row, on every page.
    fn drawn_lefts(document: &Document, para: usize, body_left: i64) -> Vec<Vec<i64>> {
        (0..document.inner.core.page_count())
            .flat_map(|page| drawn_pieces(document, page))
            .filter(|(index, _, _)| *index == para)
            .map(|(_, _, pieces)| pieces.iter().map(|(left, _)| left - body_left).collect())
            .collect()
    }

    #[test]
    fn saved_lines_beside_objects_are_drawn_where_hangul_saved_them() {
        // The same files as Hangul saved them, and the 한글 문서 and MS Word ones laid out again:
        // every line piece holding text is drawn from its column start, in the anchor paragraph
        // and the paragraphs after it (Jueony drew the lines of a paragraph narrowed alike on
        // every line from the column's left, and the line after an anchor line whose right piece
        // stayed empty on that line).
        for (name, bytes, relaid) in [("hangul", HANGUL, false), ("word", WORD, false), ("gaps-hangul", GAPS_HANGUL, false), ("gaps-word", GAPS_WORD, false), ("hangul relaid", HANGUL, true), ("word relaid", WORD, true)] {
            let mut document = open_document(bytes).unwrap();
            if relaid {
                document.inner.core.relayout_for_compatible_document();
            }
            let body_left = drawn_pieces(&document, 0)[0].2[0].0;
            let body_top = drawn_pieces(&document, 0)[0].1;
            let mut wrong = Vec::new();
            let mut after_table = false;
            for (index, para) in document.inner.core.document().sections[0].paragraphs.iter().enumerate().skip(1) {
                if para.controls.iter().any(|control| matches!(control, ::rhwp::model::control::Control::Table(_))) {
                    after_table = true;
                } else if !para.controls.is_empty() {
                    after_table = false;
                }
                if para.text.trim().is_empty() {
                    continue;
                }
                // The pieces holding text: an empty one starts where the next starts or past the
                // paragraph's text.
                let units = para.text.encode_utf16().count() as u32 + 8 * para.controls.len() as u32;
                let mut expected: Vec<(i32, Vec<i64>)> = Vec::new();
                for (at, seg) in para.line_segs.iter().enumerate() {
                    let next = para.line_segs.get(at + 1).map(|next| next.text_start);
                    let empty = next == Some(seg.text_start) || (next.is_none() && seg.text_start >= units && at > 0);
                    match expected.last_mut() {
                        Some((vpos, row)) if *vpos == seg.vertical_pos => { if !empty { row.push(i64::from(seg.column_start)) } }
                        _ => expected.push((seg.vertical_pos, if empty { Vec::new() } else { vec![i64::from(seg.column_start)] })),
                    }
                }
                let expected: Vec<Vec<i64>> = expected.into_iter().map(|(_, row)| row).collect();
                let drawn = drawn_lefts(&document, index, body_left);
                let close = drawn.len() == expected.len()
                    && drawn.iter().zip(&expected).all(|(drawn, expected)| {
                        drawn.len() == expected.len() && drawn.iter().zip(expected).all(|(a, b)| (a - b).abs() <= 40)
                    });
                if !close {
                    wrong.push(format!("P{index}: saved {expected:?} drawn {drawn:?}"));
                }
                // Each row stands at its saved position under the body's top (the head paragraph's
                // line); not after a table anchored in a paragraph with text (the right table of
                // the first two files, the left one with margins of the gap files), whose next
                // lines are still pushed down.
                let table_lane = after_table;
                if !relaid && !table_lane {
                    let mut tops: Vec<i64> = (0..document.inner.core.page_count())
                        .flat_map(|page| drawn_pieces(&document, page))
                        .filter(|(at, _, _)| *at == index)
                        .map(|(_, top, _)| top - body_top)
                        .collect();
                    tops.dedup();
                    let mut saved: Vec<i64> = para.line_segs.iter().map(|seg| i64::from(seg.vertical_pos)).collect();
                    saved.dedup();
                    if tops.len() > saved.len() || tops.iter().zip(&saved).any(|(top, vpos)| (top - vpos).abs() > 2) {
                        wrong.push(format!("P{index}: saved tops {saved:?} drawn {tops:?}"));
                    }
                }
            }
            assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
        }
    }

    #[test]
    fn typing_beside_an_object_keeps_the_lines_beside_it() {
        // Typing into the first paragraph after the anchor of the left rectangle (paragraph 2)
        // and of the one in the middle (paragraph 8) lays them out again beside the object: rows
        // inside its band keep Hangul's pieces, as Hangul 2024 keeps them (12-19).
        for bytes in [HANGUL, WORD] {
            let mut document = open_document(bytes).unwrap();
            let saved = pieces(&document);
            document.inner.core.insert_text_native(0, 2, 0, "가").unwrap();
            document.inner.core.insert_text_native(0, 8, 0, "가").unwrap();
            let typed = pieces(&document);
            for index in [2, 8] {
                let inside = saved[index].iter().filter(|row| row.len() > 1 || row[0].1 < 42520).count();
                assert!(inside > 0);
                assert_eq!(typed[index][..inside], saved[index][..inside], "paragraph {index}: {:?}", typed[index]);
            }
        }
    }

    const HANGUL: &[u8] =include_bytes!("../../tests/fixtures/hangul-text-wrap-hangul.hwpx");
    const WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-text-wrap-word.hwpx");
    const GAPS_HANGUL: &[u8] = include_bytes!("../../tests/fixtures/hangul-text-wrap-gaps-hangul.hwpx");
    const GAPS_WORD: &[u8] = include_bytes!("../../tests/fixtures/hangul-text-wrap-gaps-word.hwpx");
}
