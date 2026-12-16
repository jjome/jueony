//! Column zones (다단 설정 나누기) and bands of 배분 다단 laid out like Hangul 2024: where a zone
//! starts under the one before it, how its columns share the lines, and which zones and bands
//! follow footnotes onto the next page.
//!
//! Hangul 2024 (12-16, private COM instance): A4 documents of one-line 10 pt paragraphs `Line 1`
//! .. built with `MultiColumn` (새 다단으로), `BreakColumn` and `InsertFootnote`, saved as HWPX and
//! drawn with `CreatePageImage` at 300 dpi. A new zone starts 1134 HWPUNIT under the bottom of
//! the lowest line of the zone before it (the line box without its line spacing), whatever the
//! line spacing (100, 160, 250 %) or font size of either zone, the column counts (1, 2, 3), the
//! gaps or a one-column zone's 간격. A newspaper zone followed by another zone on its page shares
//! its lines out over its columns (10 lines 5+5, 9 lines 5+4); the last zone of a page fills its
//! columns in turn. A column break in 배분 다단 closes a band whose lines are shared out the same
//! way (also in the first column) and starts the next band 1134 HWPUNIT under it. A page holding
//! footnotes takes no further zone or band (with the notes under the text too); the zone or band
//! before stays in its first column.
use crate::{new_document, open_document, BodyParagraph, NewDocument, PageLength, TextPosition};

/// Per page, the body lines `Line n`: (n, x, y) of each line box at 96 dpi.
fn page_lines(document: &crate::Document) -> Vec<Vec<(u32, f64, f64)>> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    fn text(node: &RenderNode, out: &mut String) {
        if let RenderNodeType::TextRun(run) = &node.node_type {
            if !run.style.superscript {
                out.push_str(run.display_or_text());
            }
        }
        for child in &node.children {
            text(child, out);
        }
    }
    fn lines(node: &RenderNode, out: &mut Vec<(u32, f64, f64)>) {
        if matches!(node.node_type, RenderNodeType::FootnoteArea) {
            return;
        }
        if let RenderNodeType::TextLine(_) = &node.node_type {
            let mut line = String::new();
            text(node, &mut line);
            if let Some(number) = line.trim().strip_prefix("Line").and_then(|rest| rest.trim().parse().ok()) {
                out.push((number, node.bbox.x, node.bbox.y));
            }
            return;
        }
        for child in &node.children {
            lines(child, out);
        }
    }
    (0..document.inner.core.page_count()).map(|page| {
        let tree = document.inner.core.build_page_render_tree(page).unwrap();
        let mut found = Vec::new();
        lines(&tree.root, &mut found);
        found.sort_by_key(|line| line.0);
        found
    }).collect()
}

/// One zone of a Jueony-made document: its columns and gap, how many lines it holds, and the
/// lines (counted in the zone from 1) followed by a footnote or by a column break.
struct Zone {
    columns: u8,
    gap: u32,
    lines: usize,
    notes: &'static [usize],
    breaks: &'static [usize],
}

const fn zone(columns: u8, gap: u32, lines: usize) -> Zone {
    Zone { columns, gap, lines, notes: &[], breaks: &[] }
}

/// A Jueony-made A4 document of one-line paragraphs `Line 1` ..: the first zone in the section's
/// columns (of `kind`: 0 일반, 1 배분), each later one begun with a 다단 설정 나누기.
fn zones(kind: u8, spec: &[Zone]) -> crate::Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    if spec[0].columns > 1 {
        assert_eq!(document.set_section_columns(0, spec[0].columns, PageLength(spec[0].gap)), Ok(true));
    }
    if kind != 0 {
        assert_eq!(document.set_section_column_kind(0, kind), Ok(true));
    }
    // Each line's text, then the break after it at its end; the notes last.
    let total: usize = spec.iter().map(|zone| zone.lines).sum();
    let mut paragraph = 0;
    for (index, zone) in spec.iter().enumerate() {
        for line in 1..=zone.lines {
            let text = format!("Line {}", paragraph + 1);
            document.inner.core.insert_text_native(0, paragraph, 0, &text).unwrap();
            if paragraph + 1 == total {
                break;
            }
            let end = TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte: text.len() };
            if line == zone.lines {
                let next = &spec[index + 1];
                document.insert_multi_column_break(end, next.columns, PageLength(next.gap))
                    .unwrap_or_else(|error| panic!("zone break after {text}: {error:?}"));
            } else if zone.breaks.contains(&line) {
                document.insert_column_break(end).unwrap_or_else(|error| panic!("column break after {text}: {error:?}"));
            } else {
                document.inner.core.split_paragraph_native(0, paragraph, text.chars().count(), None).unwrap();
            }
            paragraph += 1;
        }
    }
    let mut paragraph = 0;
    for zone in spec {
        for line in 1..=zone.lines {
            let text = format!("Line {}", paragraph + 1);
            let core = &mut document.inner.core;
            if zone.notes.contains(&line) {
                let made: serde_json::Value = serde_json::from_str(&core.insert_footnote_native(0, paragraph, text.chars().count()).unwrap()).unwrap();
                let control = usize::try_from(made["controlIdx"].as_u64().unwrap()).unwrap();
                core.insert_text_in_footnote_native(0, paragraph, control, 0, 2, &format!("note {}", paragraph + 1)).unwrap();
            }
            paragraph += 1;
        }
    }
    document
}

/// Where Hangul 2024 draws a line: (line, page, the columns and gap of its zone, its column,
/// the top of its glyphs in Hangul's 300 dpi page image; `Line 1` is at 418 on every page).
type Place = (u32, usize, u8, u32, u8, u32);

/// Checks the lines of `document` against Hangul's places: the page, the column's x (from the
/// A4 body, 30 mm from the left and 150 mm wide) and the line's distance below `Line 1` within
/// 1 px at 96 dpi.
fn assert_places(document: &crate::Document, places: &[Place], what: &str) {
    let pages = page_lines(document);
    let first = pages[0].iter().find(|line| line.0 == 1).copied().unwrap_or_else(|| panic!("{what}: no Line 1 in {pages:?}"));
    for &(number, page, columns, gap, column, ink) in places {
        let found = pages.iter().position(|lines| lines.iter().any(|line| line.0 == number));
        assert_eq!(found, Some(page), "{what}: the page of Line {number}: {pages:?}");
        let (_, x, y) = pages[page].iter().find(|line| line.0 == number).copied().unwrap();
        let width = (42520.0 - f64::from(columns - 1) * f64::from(gap)) / f64::from(columns);
        let want_x = first.1 + f64::from(column) * (width + f64::from(gap)) * 96.0 / 7200.0;
        let want_y = first.2 + (f64::from(ink) - 418.0) * 96.0 / 300.0;
        assert!((x - want_x).abs() < 1.0, "{what}: Line {number} at x {x:.2}, Hangul {want_x:.2} (column {column}): {pages:?}");
        assert!((y - want_y).abs() < 1.0, "{what}: Line {number} at y {y:.2}, Hangul {want_y:.2}: {pages:?}");
    }
}

/// Five lines in one column, then two columns (gap 2268) to line 85: the second zone starts
/// under the first and its columns fill in turn (36 lines each).
const ONE_TWO: &[Place] = &[
    (1, 0, 1, 0, 0, 418), (5, 0, 1, 0, 0, 685), (6, 0, 2, 2268, 0, 773), (41, 0, 2, 2268, 0, 3107),
    (42, 0, 2, 2268, 1, 773), (77, 0, 2, 2268, 1, 3107), (78, 1, 2, 2268, 0, 418),
];
/// One column → two → one → three (gap 1000) → two (gap 4000) → one (간격 10 mm) → one.
const SEVEN: &[Place] = &[
    (5, 0, 1, 0, 0, 685), (6, 0, 2, 0, 0, 773), (10, 0, 2, 0, 0, 1040), (11, 0, 2, 0, 1, 773),
    (15, 0, 2, 0, 1, 1040), (16, 0, 1, 0, 0, 1129), (20, 0, 1, 0, 0, 1396), (21, 0, 3, 1000, 0, 1485),
    (23, 0, 3, 1000, 0, 1618), (24, 0, 3, 1000, 1, 1485), (27, 0, 3, 1000, 2, 1485), (29, 0, 3, 1000, 2, 1618),
    (30, 0, 2, 4000, 0, 1707), (33, 0, 2, 4000, 1, 1707), (35, 0, 2, 4000, 1, 1840), (36, 0, 1, 0, 0, 1929),
    (38, 0, 1, 0, 0, 2062), (39, 0, 1, 0, 0, 2151), (41, 0, 1, 0, 0, 2285),
];
/// Two columns (ten lines, 5+5) then three columns.
const TWO_THREE: &[Place] = &[
    (1, 0, 2, 0, 0, 418), (5, 0, 2, 0, 0, 684), (6, 0, 2, 0, 1, 418), (10, 0, 2, 0, 1, 684),
    (11, 0, 3, 0, 0, 773), (19, 0, 3, 0, 0, 1307),
];
/// Nine lines in two columns share out 5+4; the next zone starts under the longer column.
const UNEVEN: &[Place] = &[
    (6, 0, 2, 0, 0, 773), (10, 0, 2, 0, 0, 1040), (11, 0, 2, 0, 1, 773), (14, 0, 2, 0, 1, 973),
    (15, 0, 1, 0, 0, 1129), (17, 0, 1, 0, 0, 1262),
];
/// A footnote after line 8 in the two-column zone: the zone keeps its lines in the first
/// column and the one-column zone after it starts on page 2 (also with the notes under the text).
const NOTE_TWO_COLUMNS: &[Place] = &[
    (6, 0, 2, 0, 0, 773), (15, 0, 2, 0, 0, 1373), (16, 1, 1, 0, 0, 418), (20, 1, 1, 0, 0, 684),
];
/// 배분 두 단 with column breaks after lines 6 and 12: bands of 3+3, 3+3 and 4+4 lines.
const BANDS: &[Place] = &[
    (1, 0, 2, 0, 0, 418), (3, 0, 2, 0, 0, 551), (4, 0, 2, 0, 1, 418), (6, 0, 2, 0, 1, 551),
    (7, 0, 2, 0, 0, 640), (9, 0, 2, 0, 0, 773), (10, 0, 2, 0, 1, 640), (12, 0, 2, 0, 1, 773),
    (13, 0, 2, 0, 0, 862), (16, 0, 2, 0, 0, 1062), (17, 0, 2, 0, 1, 862), (20, 0, 2, 0, 1, 1062),
];
/// The same with a footnote after line 3: the first band stays in its first column on page 1
/// and the next bands start on page 2.
const NOTE_BANDS: &[Place] = &[
    (1, 0, 2, 0, 0, 418), (6, 0, 2, 0, 0, 751), (7, 1, 2, 0, 0, 418), (9, 1, 2, 0, 0, 551),
    (10, 1, 2, 0, 1, 418), (12, 1, 2, 0, 1, 551), (13, 1, 2, 0, 0, 640), (16, 1, 2, 0, 0, 840),
    (17, 1, 2, 0, 1, 640), (20, 1, 2, 0, 1, 840),
];

/// Hangul's own files are drawn where Hangul draws them. Before 12-16 a zone after a one-column
/// zone started 1200 HWPUNIT under the first zone's line spacing (8.9 px lower than Hangul) and
/// one after several columns right under their line spacing (7 px higher).
#[test]
fn hanguls_zones_start_under_the_lowest_line_like_hangul() {
    let files: [(&[u8], &str, &[Place]); 7] = [
        (include_bytes!("../../tests/fixtures/hangul-zone-gap-one-two.hwpx"), "one → two", ONE_TWO),
        (include_bytes!("../../tests/fixtures/hangul-zone-gap-spacing-100.hwpx"), "line spacing 100 %", &[(5, 0, 1, 0, 0, 585), (6, 0, 2, 0, 0, 673)]),
        (include_bytes!("../../tests/fixtures/hangul-zone-gap-spacing-250.hwpx"), "line spacing 250 %", &[(5, 0, 1, 0, 0, 835), (6, 0, 2, 0, 0, 923)]),
        (include_bytes!("../../tests/fixtures/hangul-zone-gap-seven.hwpx"), "seven zones", SEVEN),
        (include_bytes!("../../tests/fixtures/hangul-zone-gap-two-three.hwpx"), "two → three", TWO_THREE),
        (include_bytes!("../../tests/fixtures/hangul-zone-gap-uneven.hwpx"), "nine lines in two columns", UNEVEN),
        (include_bytes!("../../tests/fixtures/hangul-zone-distributed-bands.hwpx"), "배분 bands", BANDS),
    ];
    for (bytes, what, places) in files {
        assert_places(&open_document(bytes).unwrap(), places, &format!("Hangul's {what}"));
    }
}

/// The same documents made in Jueony (no stored line positions): the zones start, and their
/// columns share out the lines, as in Hangul. Before 12-16 a zone followed by another kept all
/// its lines in its first column.
#[test]
fn zones_made_in_jueony_lay_out_like_hangul() {
    let seven = [zone(1, 0, 5), zone(2, 0, 10), zone(1, 0, 5), zone(3, 1000, 9), zone(2, 4000, 6), zone(1, 0, 6)];
    let cases: [(u8, Vec<Zone>, &str, &[Place]); 5] = [
        (0, vec![zone(1, 0, 5), zone(2, 2268, 80)], "one → two", ONE_TWO),
        (0, seven.into(), "seven zones", &SEVEN[..17]),
        (0, vec![zone(2, 0, 10), zone(3, 0, 9)], "two → three", TWO_THREE),
        (0, vec![zone(1, 0, 5), zone(2, 0, 9), zone(1, 0, 3)], "nine lines in two columns", UNEVEN),
        (1, vec![Zone { breaks: &[6, 12], ..zone(2, 0, 20) }], "배분 bands", BANDS),
    ];
    for (kind, spec, what, places) in cases {
        assert_places(&zones(kind, &spec), places, &format!("Jueony's {what}"));
    }
}

/// A page holding footnotes takes no further zone or band, as in Hangul's files and in the same
/// documents made in Jueony. Before 12-16 a 배분 band followed its notes on the same page.
#[test]
fn zones_and_bands_after_footnotes_start_on_the_next_page_like_hangul() {
    let files: [(&[u8], &str, &[Place]); 3] = [
        (include_bytes!("../../tests/fixtures/hangul-zone-note-two-columns.hwpx"), "a note in two columns", NOTE_TWO_COLUMNS),
        (include_bytes!("../../tests/fixtures/hangul-zone-note-beneath.hwpx"), "a note under the text", NOTE_TWO_COLUMNS),
        (include_bytes!("../../tests/fixtures/hangul-zone-note-distributed.hwpx"), "a note in a 배분 band", NOTE_BANDS),
    ];
    for (bytes, what, places) in files {
        assert_places(&open_document(bytes).unwrap(), places, &format!("Hangul's {what}"));
    }
    let made = zones(0, &[zone(1, 0, 5), Zone { notes: &[3], ..zone(2, 0, 10) }, zone(1, 0, 5)]);
    assert_places(&made, NOTE_TWO_COLUMNS, "Jueony's note in two columns");
    let mut beneath = zones(0, &[zone(1, 0, 5), Zone { notes: &[3], ..zone(2, 0, 10) }, zone(1, 0, 5)]);
    let mut shape = beneath.note_shape(0, false).unwrap();
    shape.beneath_text = true;
    beneath.set_note_shape(None, false, &shape).unwrap();
    assert_places(&beneath, NOTE_TWO_COLUMNS, "Jueony's note under the text");
    let bands = zones(1, &[Zone { notes: &[3], breaks: &[6, 12], ..zone(2, 0, 20) }]);
    assert_places(&bands, NOTE_BANDS, "Jueony's note in a 배분 band");
}

/// Hangul 2024 (12-17, same instance and drawing): one-column zones of five lines `Line 1` ..
/// followed by a two-column zone, with an object paragraph closing the first zone (`end`) or
/// opening the second (`head`), and two-column zones of nine or ten lines closing with an object
/// before a one-column zone. A treat-as-char table, picture (40 × 15 mm) or equation, and a
/// floating (top and bottom) table all count as the zone's lowest line, the line box of an
/// object being the object with its outer margins: the next zone starts 1134 HWPUNIT under it,
/// and a two-column zone shares out the object paragraph with its lines (10 lines and a picture
/// 7 + 3, an equation 6 + 4, nine lines and a table 6 + 3). The spacing below the last paragraph
/// of a zone is dropped at the boundary; the spacing above the first paragraph of the new zone
/// is kept (also both together).
const OBJECT_ZONES: &[(&[u8], &str, &[Place])] = &[
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-table-end.hwpx"), "a table ending a zone", &[(5, 0, 1, 0, 0, 685), (6, 0, 2, 0, 0, 929), (11, 0, 2, 0, 0, 1262)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-table-head.hwpx"), "a table opening a zone", &[(6, 0, 2, 0, 0, 929), (11, 0, 2, 0, 0, 1262)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-float-table-end.hwpx"), "a floating table ending a zone", &[(6, 0, 2, 0, 0, 929), (11, 0, 2, 0, 0, 1262)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-float-table-head.hwpx"), "a floating table opening a zone", &[(6, 0, 2, 0, 0, 904), (11, 0, 2, 0, 0, 1237)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-picture-end.hwpx"), "a picture ending a zone", &[(6, 0, 2, 0, 0, 976), (11, 0, 2, 0, 0, 1309)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-picture-head.hwpx"), "a picture opening a zone", &[(6, 0, 2, 0, 0, 976), (11, 0, 2, 0, 0, 1309)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-equation-end.hwpx"), "an equation ending a zone", &[(6, 0, 2, 0, 0, 892), (11, 0, 2, 0, 0, 1225)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-equation-head.hwpx"), "an equation opening a zone", &[(6, 0, 2, 0, 0, 892), (11, 0, 2, 0, 0, 1225)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-two-picture-end.hwpx"), "a picture ending two columns", &[(7, 0, 2, 0, 0, 819), (8, 0, 2, 0, 1, 418), (10, 0, 2, 0, 1, 551), (11, 0, 1, 0, 0, 907), (13, 0, 1, 0, 0, 1040)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-two-equation-end.hwpx"), "an equation ending two columns", &[(6, 0, 2, 0, 0, 751), (7, 0, 2, 0, 1, 418), (10, 0, 2, 0, 1, 618), (11, 0, 1, 0, 0, 840), (13, 0, 1, 0, 0, 973)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-two-table-end.hwpx"), "a table ending two columns", &[(6, 0, 2, 0, 0, 751), (7, 0, 2, 0, 1, 418), (9, 0, 2, 0, 1, 551), (10, 0, 1, 0, 0, 840), (12, 0, 1, 0, 0, 973)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-two-picture-head.hwpx"), "a picture opening two columns", &[(5, 0, 2, 0, 0, 684), (10, 0, 2, 0, 1, 684), (11, 0, 2, 0, 0, 976), (16, 0, 2, 0, 0, 1309)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-spacing-above.hwpx"), "spacing above the new zone", &[(6, 0, 2, 0, 0, 815), (11, 0, 2, 0, 0, 1148)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-spacing-below.hwpx"), "spacing below the zone", &[(6, 0, 2, 0, 0, 773), (11, 0, 2, 0, 0, 1107)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-spacing-both.hwpx"), "spacing below and above", &[(6, 0, 2, 0, 0, 794), (11, 0, 2, 0, 0, 1128)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-two-spacing-above.hwpx"), "spacing above after two columns", &[(5, 0, 2, 0, 0, 684), (6, 0, 2, 0, 1, 418), (11, 0, 1, 0, 0, 815), (13, 0, 1, 0, 0, 948)]),
    (include_bytes!("../../tests/fixtures/hangul-zone-obj-two-spacing-below.hwpx"), "spacing below two columns", &[(5, 0, 2, 0, 0, 684), (6, 0, 2, 0, 1, 418), (11, 0, 1, 0, 0, 773), (13, 0, 1, 0, 0, 907)]),
];

/// Hangul's files with objects or paragraph spacing at a zone boundary are drawn where Hangul
/// draws them. Before 12-17 such zones were joined with the older estimates (1200 HWPUNIT after
/// a one-column zone, the table band's remaining height) and kept their lines in one column.
#[test]
fn hanguls_zones_with_objects_and_spacing_start_like_hangul() {
    let mut failures = Vec::new();
    for (bytes, what, places) in OBJECT_ZONES {
        let document = open_document(bytes).unwrap();
        if let Err(error) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assert_places(&document, places, &format!("Hangul's {what}")))) {
            failures.push(error.downcast_ref::<String>().cloned().unwrap_or_default());
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The same boundaries in documents made in Jueony: the spacing above the first paragraph of the
/// new zone moves it down and the spacing below the last paragraph of the zone before does not.
/// Before 12-17 Jueony dropped the spacing above at the zone's top and counted the one below.
#[test]
fn zones_with_paragraph_spacing_made_in_jueony_lay_out_like_hangul() {
    // The wrapper's 문단 모양 edit shifts stored lines for a changed spacing below only in one plain
    // column, so the spacings go straight to the engine here.
    let spaced = |before: i32, after: i32| {
        let mut document = zones(0, &[zone(1, 0, 5), zone(2, 0, 6)]);
        let core = &mut document.inner.core;
        core.apply_para_format_native(0, 4, &format!(r#"{{"spacingAfter":{after}}}"#)).unwrap();
        core.apply_para_format_native(0, 5, &format!(r#"{{"spacingBefore":{before}}}"#)).unwrap();
        document
    };
    // The model keeps paragraph spacing in 1/14400 inch: 2000 is Hangul's 1000 HWPUNIT.
    assert_places(&spaced(2000, 0), &[(6, 0, 2, 0, 0, 815), (11, 0, 2, 0, 0, 1148)], "Jueony's spacing above the new zone");
    assert_places(&spaced(0, 2000), &[(6, 0, 2, 0, 0, 773), (11, 0, 2, 0, 0, 1107)], "Jueony's spacing below the zone");
    // Only the zone's first line: with both spacings Jueony still draws the lines after it 500
    // HWPUNIT higher than Hangul (left over, see the comparison doc).
    assert_places(&spaced(1000, 2000), &[(6, 0, 2, 0, 0, 794)], "Jueony's spacing below and above");
}

/// Writes the engine's line boxes of the files in `JUEONY_YE_PROBE` (`;`-separated) and of the
/// Jueony-made cases to the file named by `JUEONY_YE_PROBE_OUT`; does nothing without it.
#[test]
fn probe_zone_lines() {
    use std::fmt::Write as _;
    let Ok(out) = std::env::var("JUEONY_YE_PROBE_OUT") else { return };
    let mut text = String::new();
    let mut dump = |name: &str, document: &crate::Document| {
        writeln!(text, "== {name}").unwrap();
        let _ = std::fs::write(&out, &text);
        for (index, page) in page_lines(document).iter().enumerate() {
            let mut rows: Vec<(f64, Vec<(u32, f64)>)> = Vec::new();
            for (number, x, y) in page {
                match rows.iter_mut().find(|row| (row.0 - y).abs() < 0.05) {
                    Some(row) => row.1.push((*number, *x)),
                    None => rows.push((*y, vec![(*number, *x)])),
                }
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            let rows: Vec<String> = rows.iter().map(|(y, lines)| format!("{y:.2}{:?}", lines.iter().map(|(n, x)| format!("{n}@{x:.0}")).collect::<Vec<_>>())).collect();
            writeln!(text, "  page {index}: {}", rows.join(" ")).unwrap();
        }
        if std::env::var("JUEONY_YE_ITEMS").is_ok() {
            writeln!(text, "{}", document.inner.core.dump_page_items(None)).unwrap();
            for (index, paragraph) in document.inner.core.document().sections[0].paragraphs.iter().enumerate() {
                let segs: Vec<String> = paragraph.line_segs.iter().map(|seg| format!("v{} h{} s{}", seg.vertical_pos, seg.line_height, seg.line_spacing)).collect();
                writeln!(text, "  p{index} {:?} controls {} shape {} [{}]", paragraph.text.chars().take(10).collect::<String>(), paragraph.controls.len(), paragraph.para_shape_id, segs.join(", ")).unwrap();
            }
        }
    };
    let list = std::env::var("JUEONY_YE_PROBE").unwrap_or_default();
    for path in list.split(';').filter(|path| !path.is_empty()) {
        dump(path, &open_document(&std::fs::read(path).unwrap()).unwrap());
    }
    dump("made one-two",&zones(0, &[zone(1, 0, 5), zone(2, 2268, 80)]));
    dump("made seven", &zones(0, &[zone(1, 0, 5), zone(2, 0, 10), zone(1, 0, 5), zone(3, 1000, 9), zone(2, 4000, 6), zone(1, 0, 6)]));
    dump("made two-three", &zones(0, &[zone(2, 0, 10), zone(3, 0, 9)]));
    dump("made note two columns", &zones(0, &[zone(1, 0, 5), Zone { notes: &[3], ..zone(2, 0, 10) }, zone(1, 0, 5)]));
    dump("made bands", &zones(1, &[Zone { breaks: &[6, 12], ..zone(2, 0, 20) }]));
    dump("made note bands", &zones(1, &[Zone { notes: &[3], breaks: &[6, 12], ..zone(2, 0, 20) }]));
    std::fs::write(out, text).unwrap();
}
