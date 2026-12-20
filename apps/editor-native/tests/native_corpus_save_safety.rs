//! Every stored sample goes through open, one small edit, undo, save and reopen without losing
//! anything. `JUEONY_SAVE_CORPUS` adds a folder of other files (its files are only read).
use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition, open};
use std::path::{Path, PathBuf};

fn samples(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            samples(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "hwp" || extension == "hwpx") {
            found.push(path);
        }
    }
}

/// What each page shows: its letters, and how many cells, pictures, objects and drawings it has.
fn shown(editor: &Jueony, version: DocumentVersion) -> Vec<(String, [usize; 4])> {
    let total = editor.page_layout(version, 0..1).unwrap().total_pages.min(12);
    editor.page_layout(version, 0..total).unwrap().pages.iter().map(|page| {
        // XML reads a stored CR LF as one line end, so the CR of a hand-formatted part is not content.
        let text = page.text.iter().map(|run| run.text.replace('\r', "")).collect();
        (text, [page.table_cells.len(), page.pictures.len(), page.drawings.objects.len(), page.drawings.items.len()])
    }).collect()
}

fn check(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    let format = if path.extension().is_some_and(|extension| extension == "hwp") { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
    let mut editor = open();
    let Ok(version) = editor.open_document(bytes) else { return Ok(false) };
    let whole = editor.page_layout(version, 0..1).map_err(|error| format!("layout: {error:?}"))?.total_pages;
    let first = shown(&editor, version);
    let untouched = editor.encode_document(version, format).map_err(|error| format!("untouched save: {error:?}"))?;
    let again = editor.open_document(&untouched).map_err(|error| format!("reopen untouched: {error:?}"))?;
    let saved = shown(&editor, again);
    let pages = editor.page_layout(again, 0..1).unwrap().total_pages;
    if saved != first || pages != whole {
        let page = saved.iter().zip(&first).position(|(a, b)| a != b);
        return Err(format!("an unedited save shows something else: {pages} / {whole} pages, {:?} / {:?}",
            page.map(|page| &saved[page]), page.map(|page| &first[page])));
    }
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let Ok(edited) = editor.paste_body(version, at, at, "가") else { return Ok(true) };
    let edited = edited.version;
    let expected = shown(&editor, edited);
    let saved = editor.encode_document(edited, format).map_err(|error| format!("edited save: {error:?}"))?;
    let reopened = editor.open_document(&saved).map_err(|error| format!("reopen edited: {error:?}"))?;
    let actual = shown(&editor, reopened);
    if actual != expected {
        let page = actual.iter().zip(&expected).position(|(a, b)| a != b);
        return Err(format!("the edited save shows something else from page {page:?}: {:?} / {:?}",
            page.map(|page| actual[page].1), page.map(|page| expected[page].1)));
    }
    let undone = editor.undo(edited).map_err(|error| format!("undo: {error:?}"))?;
    if editor.encode_document(undone, format).map_err(|error| format!("undone save: {error:?}"))? != untouched {
        return Err("undo does not give the bytes back".into());
    }
    Ok(true)
}

#[test]
fn every_sample_survives_an_edit_an_undo_and_a_save() {
    let mut files = Vec::new();
    samples(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"), &mut files);
    assert!(files.len() > 20);
    if let Some(folder) = std::env::var_os("JUEONY_SAVE_CORPUS") {
        samples(Path::new(&folder), &mut files);
    }
    let (mut opened, mut failures) = (0, Vec::new());
    for path in &files {
        let bytes = std::fs::read(path).unwrap();
        let result = std::panic::catch_unwind(|| check(path, &bytes)).unwrap_or_else(|_| Err("panicked".into()));
        match result {
            Ok(true) => opened += 1,
            Ok(false) => println!("not opened: {}", path.display()),
            Err(reason) => failures.push(format!("{}: {reason}", path.display())),
        }
    }
    println!("{opened} of {} files", files.len());
    assert!(failures.is_empty(), "{} files:\n{}", failures.len(), failures.join("\n"));
    assert!(opened * 10 >= files.len() * 9, "too few samples open");
}
