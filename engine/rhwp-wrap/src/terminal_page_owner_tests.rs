use super::*;
use crate::open_document;
use serde_json::Value;
use sha2::{Digest, Sha256};

const OWNED: &[u8] = include_bytes!("../tests/fixtures/g070-equal-long-owned.hwpx");
const LATER: &[u8] = include_bytes!("../tests/fixtures/g070-equal-long-later-section.hwpx");
const VISIBLE: &[u8] = include_bytes!("../tests/fixtures/g070-equal-long-text-tail.hwpx");

fn paint(core: &DocumentCore) -> Vec<(Value, Value)> {
    (0..core.page_count())
        .map(|page| {
            (
                serde_json::from_str(&core.get_page_control_layout_native(page).unwrap()).unwrap(),
                serde_json::from_str(&core.get_page_text_layout_native(page).unwrap()).unwrap(),
            )
        })
        .collect()
}

fn page_of(core: &DocumentCore, section: usize, paragraph: usize) -> usize {
    let answer: Value =
        serde_json::from_str(&core.get_page_of_position_native(section, paragraph).unwrap()).unwrap();
    answer["page"].as_u64().unwrap() as usize
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn holds_table(controls: &Value, section: usize) -> bool {
    controls["controls"].as_array().unwrap().iter().any(|item| {
        item["type"] == "table"
            && item["secIdx"] == section
            && item["paraIdx"] == 1
            && item["controlIdx"] == 0
    })
}

fn last_table_page(pages: &[(Value, Value)], section: usize) -> usize {
    pages.iter().rposition(|(controls, _)| holds_table(controls, section)).unwrap()
}

fn first_table_page(pages: &[(Value, Value)], section: usize) -> usize {
    pages.iter().position(|(controls, _)| holds_table(controls, section)).unwrap()
}

fn tail_lines(pages: &[(Value, Value)], section: usize) -> Vec<(usize, &str)> {
    pages
        .iter()
        .enumerate()
        .flat_map(|(page, (_, text))| {
            text["runs"].as_array().unwrap().iter()
                .filter(move |run| run["secIdx"] == section && run["paraIdx"] == 2)
                .filter_map(move |run| {
                    let text = run["text"].as_str()?;
                    (!text.trim().is_empty()).then_some((page, text))
                })
        })
        .collect()
}

#[test]
fn g070_hidden_terminal_owner_roundtrip_and_checkpoint_undo() {
    for (fixture, section, page_count) in [(OWNED, 0, 2), (LATER, 1, 3)] {
        let source = open_document(fixture).unwrap();
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let input = if format == DocumentFormat::Hwpx {
                fixture.to_vec()
            } else {
                source.encode(format).unwrap()
            };
            let mut document = open_document(&input).unwrap();
            let core = &document.inner.core;
            let prefix = BodyParagraph { section, paragraph: 0 };
            let tail = BodyParagraph { section, paragraph: 2 };
            let baseline = paint(core);
            let original = document.encode(format).unwrap();
            assert_eq!(baseline.len(), page_count);
            assert_eq!(document.paragraph_text(tail).unwrap(), "");
            assert!(tail_lines(&baseline, section).is_empty());
            // The 나누지 않음 table, taller than the body with 쪽 영역 안으로 제한 off, stands whole
            // at its anchor below the prefix and runs past the paper, as Hangul 2024 keeps it
            // (12-14); the empty end paragraph opens the next, last page on its own.
            let table_page = last_table_page(&baseline, section);
            assert_eq!(first_table_page(&baseline, section), table_page);
            assert_eq!(table_page, page_count - 2);
            assert_eq!(page_of(core, section, 0), table_page);
            let owner = page_count - 1;
            assert_eq!(page_of(core, section, 2), owner);
            assert!(core.get_page_of_position_native(section, 999).is_err());
            assert!(core.get_page_of_position_native(999, 2).is_err());
            assert_eq!(paint(core), baseline);
            assert_eq!(document.encode(format).unwrap(), original);

            let before = document.checkpoint().unwrap();
            document.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph: prefix, bytes: 0..0 },
                replacement: "검증 ",
            }).unwrap();
            let edited = paint(&document.inner.core);
            assert_ne!(edited, baseline);
            assert_eq!(edited.len(), page_count);
            assert_eq!(last_table_page(&edited, section), table_page);
            assert_eq!(page_of(&document.inner.core, section, 2), owner);
            let saved = document.encode(format).unwrap();
            let reopened = open_document(&saved).unwrap();
            assert!(reopened.paragraph_text(prefix).unwrap().starts_with("검증 "));
            assert_eq!(reopened.paragraph_text(tail).unwrap(), "");
            assert_eq!(page_of(&reopened.inner.core, section, 2), owner);
            assert_eq!(paint(&reopened.inner.core), edited);

            document.restore_checkpoint(&before).unwrap();
            assert_eq!(page_of(&document.inner.core, section, 2), owner);
            assert_eq!(paint(&document.inner.core), baseline);
            assert_eq!(document.encode(format).unwrap(), original);
            eprintln!(
                "G070 {format:?} section {section} pages {page_count} owner {owner} input {} saved {} paint {}",
                digest(&input), digest(&saved), digest(&serde_json::to_vec(&edited).unwrap()),
            );
        }
    }
}

#[test]
fn g070_visible_terminal_paragraph_has_its_own_paint_and_page() {
    let source = open_document(VISIBLE).unwrap();
    for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
        let bytes = source.encode(format).unwrap();
        let reopened = open_document(&bytes).unwrap();
        let core = &reopened.inner.core;
        let pages = paint(core);
        let lines = tail_lines(&pages, 0);
        assert!(!lines.is_empty());
        assert_eq!(page_of(core, 0, 2), lines[0].0);
        assert!(lines[0].0 > last_table_page(&pages, 0));
    }
}
