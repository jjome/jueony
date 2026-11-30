//! Diagnostic probe for the reopened HWP nested split that the reopen layout guard rolls back
//! (`table_nested.rs`, HWP iteration). It is not a regression test: it prints facts and fails
//! only when the probe itself cannot run.
//!
//! Run: `cargo test -p rhwp-wrap --test nested_span_hwp_drift_probe -- --ignored --nocapture`
//!
//! It prints:
//! 1. the host shape against the premise of the G132 spacing allowance (`a198f7661`): the host
//!    paragraph index and controls, the outer table's treat-as-char flag and row count, the
//!    host's stored rows, and whether the next paragraph stores any row (the allowance needs none);
//! 2. the first text run and the first control-layout value that differ between the live split
//!    and its same-format HWP reopen. The split runs on the engine core, outside the wrapper's
//!    guard, exactly as `EngineDocument::open` loads it.

use rhwp::{model::control::Control, DocumentCore};
use rhwp_wrap::{open_document, BodyParagraph, CellParagraph, DocumentFormat, NestedTableAddress, TableAddress};
use serde_json::Value;

const INPUT: &str = r#"<table style="width:480px"><tr><td style="width:360px">바깥본문
<table style="width:240px">
  <tr><td style="width:80px">왼쪽</td><td style="width:160px"><b>오른쪽</b></td></tr>
  <tr><td style="width:80px">폭기준</td><td style="width:160px">나머지</td></tr>
</table></td><td style="width:120px">이웃셀</td></tr></table><p>다음본문</p>"#;

struct Found {
    host: usize,
    outer: usize,
    row: u16,
    column: u16,
    paragraph: usize,
    control: usize,
}

fn find(core: &DocumentCore) -> Found {
    for (host, para) in core.document().sections[0].paragraphs.iter().enumerate() {
        for (outer, control) in para.controls.iter().enumerate() {
            let Control::Table(table) = control else { continue };
            let cell = &table.cells[0];
            for (paragraph, line) in cell.paragraphs.iter().enumerate() {
                if let Some(control) = line.controls.iter().position(|entry| matches!(entry, Control::Table(_))) {
                    return Found { host, outer, row: cell.row, column: cell.col, paragraph, control };
                }
            }
        }
    }
    panic!("fixture has no nested table");
}

fn describe(label: &str, core: &DocumentCore, found: &Found) {
    let section = &core.document().sections[0];
    let host = &section.paragraphs[found.host];
    let kinds: Vec<&str> = host.controls.iter().map(|control| match control {
        Control::SectionDef(_) => "SectionDef",
        Control::ColumnDef(_) => "ColumnDef",
        Control::Table(_) => "Table",
        _ => "Other",
    }).collect();
    let Control::Table(outer) = &host.controls[found.outer] else { panic!("{label}: outer table moved") };
    eprintln!("{label}: pages={} paragraphs={} host={} controls={kinds:?} host_text_empty={} treat_as_char={} rows={}",
        core.page_count(), section.paragraphs.len(), found.host, host.text.is_empty(),
        outer.common.treat_as_char, outer.row_count);
    eprintln!("{label}: host rows {:?}", host.line_segs);
    match section.paragraphs.get(found.host + 1) {
        Some(next) => eprintln!("{label}: next paragraph {:?} stores {} rows {:?}", next.text, next.line_segs.len(), next.line_segs),
        None => eprintln!("{label}: no paragraph after the host"),
    }
}

fn first_difference(path: String, live: &Value, saved: &Value) -> Option<(String, String, String)> {
    match (live, saved) {
        (Value::Array(left), Value::Array(right)) => {
            for (index, (a, b)) in left.iter().zip(right).enumerate() {
                if let Some(found) = first_difference(format!("{path}[{index}]"), a, b) {
                    return Some(found);
                }
            }
            (left.len() != right.len()).then(|| (format!("{path}.len"), left.len().to_string(), right.len().to_string()))
        }
        (Value::Object(left), Value::Object(right)) => {
            for (key, a) in left {
                match right.get(key) {
                    Some(b) => if let Some(found) = first_difference(format!("{path}.{key}"), a, b) { return Some(found); },
                    None => return Some((format!("{path}.{key}"), a.to_string(), "missing".into())),
                }
            }
            right.keys().find(|key| !left.contains_key(*key))
                .map(|key| (format!("{path}.{key}"), "missing".into(), right[key].to_string()))
        }
        _ => (live != saved).then(|| (path, live.to_string(), saved.to_string())),
    }
}

fn parse(json: String) -> Value {
    serde_json::from_str(&json).unwrap()
}

#[test]
#[ignore = "diagnostic: prints why the reopened HWP nested split drifts; run with --ignored --nocapture"]
fn probe_reopened_hwp_nested_split_drift() {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.paste_html_native(0, 0, 0, INPUT).unwrap();
    let source = core.export_hwpx_native().unwrap();
    let found = find(&DocumentCore::from_bytes(&source).unwrap());
    let parent = CellParagraph {
        table: TableAddress { anchor: BodyParagraph { section: 0, paragraph: found.host }, control: found.outer },
        row: found.row, column: found.column, paragraph: found.paragraph,
    };
    let mut document = open_document(&source).unwrap();
    document.merge_nested_table_cells(NestedTableAddress { parent, control: found.control }, 0, 0, 1).unwrap();
    let merged = document.encode(DocumentFormat::Hwp).unwrap();

    let mut live = DocumentCore::from_bytes(&merged).unwrap();
    let found = find(&live);
    describe("reopened merge", &live, &found);
    // The wrapper's split path: the first outer cell, then the nested table.
    let path = [(found.outer, 0, found.paragraph), (found.control, 0, 0)];
    live.reshape_nested_table_cells_native(0, found.host, &path, 0, 0, None).unwrap();
    describe("live split", &live, &found);
    let saved = live.export_hwp_with_adapter_snapshot_with_report().unwrap();
    eprintln!("same-format save: content loss empty = {}", saved.content_loss().is_empty());
    let reopened = DocumentCore::from_bytes(&saved.into_bytes()).unwrap();
    describe("reopened split", &reopened, &found);

    let text = |core: &DocumentCore| parse(core.get_page_text_layout_native(0).unwrap());
    let (live_text, saved_text) = (text(&live), text(&reopened));
    let runs = |value: &Value| value["runs"].as_array().cloned().unwrap_or_default();
    let (live_runs, saved_runs) = (runs(&live_text), runs(&saved_text));
    eprintln!("text runs: live={} reopened={}", live_runs.len(), saved_runs.len());
    match live_runs.iter().zip(&saved_runs).position(|(a, b)| a != b) {
        Some(index) => eprintln!("first differing run {index}:\n  live     {}\n  reopened {}", live_runs[index], saved_runs[index]),
        None => eprintln!("text runs: no differing run in the common prefix"),
    }
    let controls = |core: &DocumentCore| parse(core.get_page_control_layout_native(0).unwrap());
    match first_difference(String::from("controls"), &controls(&live), &controls(&reopened)) {
        Some((path, a, b)) => eprintln!("first control-layout difference at {path}:\n  live     {a}\n  reopened {b}"),
        None => eprintln!("control layout: identical"),
    }
}
