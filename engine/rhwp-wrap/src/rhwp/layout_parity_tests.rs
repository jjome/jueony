//! How closely the engine's own line breaking follows Hangul 2024's, over every Hangul-made
//! document in the repository. Hangul stores the lines it laid out (LINE_SEG / linesegarray); the
//! engine lays each section's body paragraphs out again and the two are compared paragraph by
//! paragraph. Run on demand:
//!
//! `JUEONY_LAYOUT_PARITY=<report path> cargo test -p rhwp-wrap --lib layout_parity -- --ignored`

use std::path::{Path, PathBuf};

use ::rhwp::renderer::composer::lineseg_compare::compare_line_segs;
use ::rhwp::DocumentCore;

fn hangul_made(path: &Path, bytes: &[u8]) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        // Every HWP fixture here was saved by Hangul or by Jueony; Jueony's carry its own stream.
        Some("hwp") => !bytes.windows(b"JueonyWriteProtection".len()).any(|part| part == b"JueonyWriteProtection"),
        Some("hwpx") => {
            let text = String::from_utf8_lossy(bytes);
            text.contains("Hancom Office Hangul") || text.contains("Hancom")
        }
        _ => false,
    }
}

fn documents(root: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            documents(&path, found);
        } else if matches!(path.extension().and_then(|ext| ext.to_str()), Some("hwp" | "hwpx")) {
            found.push(path);
        }
    }
}

#[derive(Default)]
struct Tally {
    documents: usize,
    paragraphs: usize,
    breaks_differ: usize,
    count_differs: usize,
}

#[test]
#[ignore = "a report over every fixture; set JUEONY_LAYOUT_PARITY to its path"]
fn layout_parity() {
    let report = std::env::var("JUEONY_LAYOUT_PARITY").expect("JUEONY_LAYOUT_PARITY");
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for folder in ["apps/editor-native/tests/fixtures", "engine/rhwp-wrap/tests/fixtures"] {
        documents(&repository.join(folder), &mut paths);
    }
    paths.sort();
    let mut tally = Tally::default();
    let mut lines = Vec::new();
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else { continue };
        if !hangul_made(path, &bytes) {
            continue;
        }
        let Ok(mut core) = DocumentCore::from_bytes(&bytes) else { continue };
        // What Hangul laid out, paragraph by paragraph.
        let stored: Vec<Vec<_>> = core.document().sections.iter()
            .map(|section| section.paragraphs.iter().map(|paragraph| paragraph.line_segs.clone()).collect())
            .collect();
        let laid = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for section in 0..stored.len() {
                core.relayout_section_body_native(section);
            }
        }));
        if laid.is_err() {
            lines.push(format!("PANIC\t{}", path.display()));
            continue;
        }
        tally.documents += 1;
        let (mut compared, mut differ) = (0, Vec::new());
        for (section, paragraphs) in stored.iter().enumerate() {
            for (index, original) in paragraphs.iter().enumerate() {
                // HWPX written by other programs leaves the heights 0: nothing to compare.
                if original.is_empty() || original[0].line_height == 0 {
                    continue;
                }
                let Some(paragraph) = core.document().sections[section].paragraphs.get(index) else { continue };
                let diff = compare_line_segs(index, original, &paragraph.line_segs);
                compared += 1;
                if !diff.line_count_match {
                    tally.count_differs += 1;
                }
                if !diff.line_breaks_match() {
                    let text: String = paragraph.text.chars().take(40).collect();
                    differ.push(format!("{section}/{index} lines {}→{} {:?}", original.len(), paragraph.line_segs.len(), text));
                }
            }
        }
        tally.paragraphs += compared;
        tally.breaks_differ += differ.len();
        let name = path.strip_prefix(&repository).unwrap_or(path).display().to_string();
        lines.push(format!("{}\t{compared}\t{}\t{}", differ.len(), name, differ.iter().take(3).cloned().collect::<Vec<_>>().join(" | ")));
    }
    lines.sort_by(|a, b| b.cmp(a));
    let head = format!(
        "documents {} · paragraphs compared {} · line breaks differ {} ({:.1}%) · line counts differ {}",
        tally.documents, tally.paragraphs, tally.breaks_differ,
        100.0 * tally.breaks_differ as f64 / tally.paragraphs.max(1) as f64, tally.count_differs,
    );
    std::fs::write(&report, format!("{head}\n{}\n", lines.join("\n"))).unwrap();
    println!("{head}");
}

/// The advances Hangul 2024 gives letters 함초롬바탕 lacks (measured 12-22): the Cyrillic
/// extensions as wide as 가, U+0100 wider than the font's own 0.706, and none for letters the
/// engine's own tables hold.
#[test]
fn rare_letters_of_hcr_batang_take_hangul_widths() {
    use ::rhwp::renderer::layout::hcr_batang_em;
    assert_eq!(hcr_batang_em('\u{A640}'), Some(1.0));
    assert!(hcr_batang_em('\u{0100}').is_some_and(|em| em > 0.706 && em < 0.76));
    assert_eq!(hcr_batang_em('A'), None);
    assert_eq!(hcr_batang_em('가'), None);
}
