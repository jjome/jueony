//! N022 opt-in comparison with an installed Hancom 2024. Both tests are ignored and
//! need `JUEONY_N022_HANCOM_DIR`, a writable folder used for the whole procedure:
//!
//! 1. `n022_hancom_margin_fixture_writer` writes `input.hwp` and `input.hwpx`.
//! 2. In Hancom 2024, open each input, leave the caret in the first paragraph, press one
//!    chord once, and save as `<chord>.<ext>` beside it (for example `ctrl-f7.hwpx`).
//!    Reopen the input for every chord. Chord names are listed in `CHORDS`.
//! 3. `n022_hancom_saved_chords_match_native_measures` compares every saved file with
//!    the native key table and reports which Ctrl+F7/F8 direction Hancom used.

use std::path::PathBuf;

use jueony_editor_native::{DocumentFormat, Paragraph, ParagraphGeometry, TextPosition, open};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_D, VK_F, VK_F5, VK_F6, VK_F7, VK_F8, VK_G, VK_I};

use super::super::{BothMarginKeys, ParagraphMeasure, measure_for_chord};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const TEXT: &str = "한글 여백 기준 문단";
const NEXT_TEXT: &str = "바뀌지 않아야 할 다음 문단";
/// 10pt margins and a 5pt first line, so a one-point step in either direction is visible.
const INITIAL: (i32, i32, i32) = (2000, 2000, 1000);

/// File stem, Alt, Shift and key of every native paragraph measure chord.
const CHORDS: [(&str, bool, bool, u16); 12] = [
    ("ctrl-f5", false, false, VK_F5.0), ("ctrl-f6", false, false, VK_F6.0),
    ("ctrl-f7", false, false, VK_F7.0), ("ctrl-f8", false, false, VK_F8.0),
    ("ctrl-alt-f5", true, false, VK_F5.0), ("ctrl-alt-f6", true, false, VK_F6.0),
    ("ctrl-alt-f7", true, false, VK_F7.0), ("ctrl-alt-f8", true, false, VK_F8.0),
    ("ctrl-shift-g", false, true, VK_G.0), ("ctrl-shift-d", false, true, VK_D.0),
    ("ctrl-shift-f", false, true, VK_F.0), ("ctrl-shift-i", false, true, VK_I.0),
];

fn hancom_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("JUEONY_N022_HANCOM_DIR")
        .expect("set JUEONY_N022_HANCOM_DIR to the comparison folder"))
}

fn delta(measure: ParagraphMeasure) -> (i32, i32, i32) {
    match measure {
        ParagraphMeasure::Left(value) => (value, 0, 0),
        ParagraphMeasure::Right(value) => (0, value, 0),
        ParagraphMeasure::Both(value) => (value, value, 0),
        ParagraphMeasure::FirstLine(value) => (0, 0, value),
    }
}

fn geometry(path: &std::path::Path) -> (ParagraphGeometry, String, String) {
    let mut reader = open();
    let version = reader.open_file(path.to_owned()).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
    let geometry = reader.paragraph_geometry(version, FIRST).unwrap();
    let first = reader.paragraph(version, FIRST).unwrap().to_owned();
    let next = reader.paragraph(version, Paragraph { index: 1, ..FIRST }).unwrap_or_default().to_owned();
    (geometry, first, next)
}

#[test]
#[ignore = "writes the Hancom 2024 comparison inputs into JUEONY_N022_HANCOM_DIR"]
fn n022_hancom_margin_fixture_writer() {
    let directory = hancom_dir();
    std::fs::create_dir_all(&directory).unwrap();
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let start = TextPosition { paragraph: FIRST, byte: 0 };
    let body = seed.paste_body(blank, start, start, &format!("{TEXT}\n{NEXT_TEXT}")).unwrap().version;
    let mut initial = seed.paragraph_geometry(body, FIRST).unwrap();
    (initial.margin_left, initial.margin_right, initial.indent) = INITIAL;
    let body = seed.set_paragraph_geometry(body, FIRST, initial).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = directory.join(format!("input.{ext}"));
        std::fs::write(&path, seed.encode_document(body, format).unwrap()).unwrap();
        let (stored, first, next) = geometry(&path);
        assert_eq!((stored.margin_left, stored.margin_right, stored.indent), INITIAL, "{ext}");
        assert_eq!((first.as_str(), next.as_str()), (TEXT, NEXT_TEXT), "{ext}");
        println!("N022 Hancom input: {}", path.display());
    }
    for (name, ..) in CHORDS {
        println!("press once and save as {name}.hwp / {name}.hwpx");
    }
}

#[test]
#[ignore = "compares files saved by an installed Hancom 2024 in JUEONY_N022_HANCOM_DIR"]
fn n022_hancom_saved_chords_match_native_measures() {
    let directory = hancom_dir();
    let mut compared = 0;
    let mut mismatches = Vec::new();
    let mut both_directions = Vec::new();
    for ext in ["hwp", "hwpx"] {
        let input = directory.join(format!("input.{ext}"));
        if !input.exists() { continue; }
        let (before, first, next) = geometry(&input);
        assert_eq!((before.margin_left, before.margin_right, before.indent), INITIAL, "{ext}: input changed");
        for (name, alt, shift, key) in CHORDS {
            let saved = directory.join(format!("{name}.{ext}"));
            if !saved.exists() { continue; }
            compared += 1;
            let (after, saved_first, saved_next) = geometry(&saved);
            let measured = (after.margin_left - before.margin_left, after.margin_right - before.margin_right,
                after.indent - before.indent);
            let expected = |keys| measure_for_chord(alt, shift, key, keys).map(delta);
            let installed = expected(BothMarginKeys::InstalledHancom);
            let published = expected(BothMarginKeys::PublishedTable);
            println!("{ext} {name}: Hancom {measured:?} · native installed {installed:?} · published table {published:?}");
            if (saved_first.as_str(), saved_next.as_str()) != (first.as_str(), next.as_str())
                || (after.spacing_before, after.spacing_after) != (before.spacing_before, before.spacing_after)
            {
                mismatches.push(format!("{ext} {name}: text or spacing changed"));
            }
            if installed != published {
                match (Some(measured) == installed, Some(measured) == published) {
                    (true, _) => both_directions.push((ext, name, BothMarginKeys::InstalledHancom)),
                    (_, true) => both_directions.push((ext, name, BothMarginKeys::PublishedTable)),
                    _ => mismatches.push(format!("{ext} {name}: {measured:?} matches neither direction")),
                }
            } else if Some(measured) != installed {
                mismatches.push(format!("{ext} {name}: Hancom {measured:?}, native {installed:?}"));
            }
        }
    }
    assert!(compared > 0, "no Hancom-saved chord files in {}", directory.display());
    let mut directions: Vec<_> = both_directions.iter().map(|(.., keys)| *keys).collect();
    directions.dedup();
    if directions.len() > 1 {
        mismatches.push(format!("Ctrl+F7/F8 used both directions: {both_directions:?}"));
    }
    if let [keys] = directions.as_slice() {
        println!("Hancom Ctrl+F7/F8 direction: {keys:?} ({})", keys.description());
    }
    assert!(mismatches.is_empty(), "{compared} compared\n{}", mismatches.join("\n"));
    println!("N022 Hancom comparison: {compared} saved chord files match the native key table");
}
