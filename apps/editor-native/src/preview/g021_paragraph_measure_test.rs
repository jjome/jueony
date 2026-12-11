//! G021: the paragraph margin and first-line shortcuts on one plain body
//! paragraph. Each key changes one measure by exactly one point as one
//! history entry; the window layer maps keys to these deltas.

use super::*;
use jueony_editor_native::ParagraphGeometry;

/// One point in stored paragraph units (1/14400 inch).
const POINT: i32 = 200;
/// The furthest a margin moves either way: 999pt.
const LIMIT: i32 = 999 * POINT;
const AT_LIMIT: &str = "현재 문단의 위치가 조절 한계에 있습니다.";
const REFUSED: &str = "현재 문단의 여백 또는 첫 줄 위치를 바꿀 수 없습니다.";

fn geometry(preview: &Preview) -> ParagraphGeometry {
    preview.editor.paragraph_geometry(preview.version, preview.caret.paragraph).unwrap()
}

/// Applies one shortcut's deltas and returns how many history entries it added.
fn press(preview: &mut Preview, left: i32, right: i32, indent: i32) -> u64 {
    let before = preview.version.revision;
    preview.adjust_body_paragraph_measure(left, right, indent);
    preview.version.revision - before
}

fn store(preview: &mut Preview, stored: ParagraphGeometry) {
    let paragraph = preview.caret.paragraph;
    let version = preview.editor.set_paragraph_geometry(preview.version, paragraph, stored).unwrap();
    preview.refresh_formatted_body(version);
}

#[test]
fn g021_paragraph_measure_steps_one_point_with_limit_refusal_undo_and_reopen_in_both_formats() {
    let text = "앞한📝끝";
    let mut preview = Preview::new().unwrap();
    for unit in text.encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    // Start from zero margins and first line so the lower limit is reachable.
    let zero = ParagraphGeometry { margin_left: 0, margin_right: 0, indent: 0, ..geometry(&preview) };
    if geometry(&preview) != zero {
        store(&mut preview, zero);
    }

    // Ctrl+Alt+F6, Ctrl+Alt+F7 and Ctrl+F5 each move one measure by one point.
    assert_eq!(press(&mut preview, POINT, 0, 0), 1);
    assert_eq!(geometry(&preview), ParagraphGeometry { margin_left: POINT, ..zero });
    assert_eq!(press(&mut preview, 0, POINT, 0), 1);
    assert_eq!(press(&mut preview, 0, 0, -POINT), 1);
    let moved = ParagraphGeometry { margin_left: POINT, margin_right: POINT, indent: -POINT, ..zero };
    assert_eq!(geometry(&preview), moved);
    // Ctrl+F8 narrows both margins in one entry.
    assert_eq!(press(&mut preview, -POINT, -POINT, 0), 1);
    let narrowed = ParagraphGeometry { indent: -POINT, ..zero };
    assert_eq!(geometry(&preview), narrowed);
    // As in Hangul 2024, narrowing past zero moves the margin below it; that edit is undone here.
    assert_eq!(press(&mut preview, -POINT, 0, 0), 1);
    assert_eq!(geometry(&preview), ParagraphGeometry { margin_left: -POINT, ..narrowed });
    preview.restore_history(false);
    assert_eq!(geometry(&preview), narrowed);
    // At the lower limit (-999pt) narrowing stops without an edit.
    let lowest = ParagraphGeometry { margin_left: -LIMIT, ..narrowed };
    store(&mut preview, lowest);
    assert_eq!(press(&mut preview, -POINT, 0, 0), 0);
    assert_eq!(preview.notice(), Some(AT_LIMIT));
    assert_eq!(geometry(&preview), lowest);
    preview.restore_history(false);
    assert_eq!(geometry(&preview), narrowed);

    let scratch = tempfile::tempdir().unwrap();
    for extension in ["hwp", "hwpx"] {
        let output = scratch.path().join(format!("g021.{extension}"));
        preview.save_new_file(output.clone()).unwrap();
        let mut reopened = Preview::new().unwrap();
        reopened.open_file(output).unwrap();
        assert_eq!(reopened.editor.paragraph_geometry(reopened.version, paragraph), Ok(narrowed), "{extension}");
        assert_eq!(reopened.editor.paragraph(reopened.version, paragraph), Ok(text));
    }

    // The four edits undo one at a time.
    preview.restore_history(false);
    assert_eq!(geometry(&preview), moved);
    for _ in 0..3 {
        preview.restore_history(false);
    }
    assert_eq!(geometry(&preview), zero);
    preview.restore_history(true);
    assert_eq!(geometry(&preview), ParagraphGeometry { margin_left: POINT, ..zero });

    // A stored margin outside ±999pt refuses every key that would move it,
    // including the both-margins key, and leaves the other measures adjustable.
    let outside = ParagraphGeometry { margin_left: -LIMIT - POINT, ..zero };
    store(&mut preview, outside);
    for (left, right) in [(POINT, 0), (POINT, POINT)] {
        assert_eq!(press(&mut preview, left, right, 0), 0);
        assert_eq!(preview.notice(), Some(REFUSED));
        assert_eq!(geometry(&preview), outside);
    }
    assert_eq!(press(&mut preview, 0, 0, POINT), 1);
    assert_eq!(geometry(&preview), ParagraphGeometry { indent: POINT, ..outside });
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok(text));
}
